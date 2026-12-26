//! Read a protected iPhone file through the Airlift Books-sync route.
//!
//! AFC only exposes `/var/mobile/Media`. Airlift lets us move a file from a
//! protected directory into Media, but there is no copy operation. The file is
//! therefore relocated to a temporary Media name, read, written back to its
//! original directory, and only then is the temporary copy removed.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::afc::AfcClient;
use crate::airlift::{
    LINK_PREFIX, RECOVERED_PREFIX, SOURCE_PREFIX, build_books_plist,
    build_streaming_zip_archive, cleanup_airlift_staging, restore_books, snapshot_books,
    stage_streaming_zip,
};
use crate::airtraffic::sync_assets_via_airtraffic;
use crate::device::{ActiveDeviceSession, ConnectionMode};
use crate::flasher::{generate_token, write_system_files_batch};

const MAX_CARD_ASSET_BYTES: usize = 32 * 1024 * 1024;
const CARDS_DIRECTORY: &str = "/var/mobile/Library/Passes/Cards/";

#[derive(Debug, Serialize, Deserialize)]
struct PendingRead {
    udid: String,
    target_dir: String,
    leaf: String,
    recovered: String,
}

fn pending_root() -> PathBuf {
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Default\AppData\Local"));
    local_app_data.join("CardLift").join("pending-card-reads")
}

fn valid_leaf(leaf: &str) -> bool {
    !leaf.is_empty()
        && leaf != "."
        && leaf != ".."
        && !leaf.contains('/')
        && !leaf.contains('\\')
}

fn valid_target_dir(target_dir: &str) -> bool {
    let Some(rest) = target_dir.strip_prefix(CARDS_DIRECTORY) else {
        return false;
    };
    let Some(hash) = rest.strip_suffix(".pkpass") else {
        return false;
    };
    !hash.is_empty() && !hash.contains('/') && hash != "." && hash != ".."
}

fn journal_path(recovered: &str) -> Option<PathBuf> {
    if recovered.is_empty()
        || recovered.contains('/')
        || recovered.contains('\\')
        || recovered.contains("..")
    {
        return None;
    }
    Some(pending_root().join(format!("{recovered}.json")))
}

fn remember_pending(record: &PendingRead) -> Result<PathBuf> {
    let dir = pending_root();
    fs::create_dir_all(&dir)
        .with_context(|| format!("Could not create recovery journal {}", dir.display()))?;
    let path = journal_path(&record.recovered).context("Invalid recovery journal name")?;
    let temporary = path.with_extension("json.tmp");
    let data = serde_json::to_vec(record).context("Could not encode recovery journal")?;
    fs::write(&temporary, data)
        .with_context(|| format!("Could not write recovery journal {}", temporary.display()))?;
    fs::rename(&temporary, &path)
        .with_context(|| format!("Could not save recovery journal {}", path.display()))?;
    Ok(path)
}

fn finish_pending(path: &Path) {
    if let Err(err) = fs::remove_file(path) {
        if err.kind() != std::io::ErrorKind::NotFound {
            eprintln!("Could not remove recovery journal {}: {err}", path.display());
        }
    }
}

fn read_pending_record(path: &Path) -> Option<PendingRead> {
    let data = fs::read_to_string(path).ok()?;
    let record: PendingRead = serde_json::from_str(&data).ok()?;
    if !valid_leaf(&record.leaf) || !valid_target_dir(&record.target_dir) {
        return None;
    }
    let expected_name = journal_path(&record.recovered)?;
    if expected_name != path {
        return None;
    }
    Some(record)
}

/// Finish the write-back step of an earlier interrupted read, if one exists.
/// The temporary Media copy is kept until restoring the original succeeds.
fn recover_pending_reads<L>(
    udid: &str,
    mut log: L,
) -> Result<()>
where
    L: FnMut(&str),
{
    let dir = pending_root();
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err).context("Could not inspect pending card-read recovery"),
    };

    let mut journals: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("json"))
        .collect();
    journals.sort();

    for path in journals {
        let Some(record) = read_pending_record(&path) else {
            log("Ignoring an unreadable card-read recovery journal.");
            continue;
        };
        if record.udid != udid {
            continue;
        }

        log(&format!(
            "Restoring {} after an interrupted card read...",
            record.leaf
        ));
        let session = ActiveDeviceSession::open(Some(udid), ConnectionMode::Auto)
            .context("Could not connect to finish restoring interrupted card artwork")?;
        let afc = AfcClient::new(&session)
            .context("Could not open AFC to finish restoring interrupted card artwork")?;
        let data = if afc.exists(&record.recovered) {
            let size = afc.file_size(&record.recovered).unwrap_or(0);
            if size == 0 || size > MAX_CARD_ASSET_BYTES {
                bail!(
                    "A recovery copy exists at /var/mobile/Media/{} with an invalid size ({} bytes); leaving it untouched.",
                    record.recovered,
                    size
                );
            }
            Some(
                afc.read_file(&record.recovered).with_context(|| {
                    format!(
                        "Could not read the recovery copy /var/mobile/Media/{}",
                        record.recovered
                    )
                })?,
            )
        } else {
            None
        };
        drop(afc);
        drop(session);

        let Some(data) = data else {
            finish_pending(&path);
            log("The interrupted card file is no longer in Media; recovery journal cleared.");
            continue;
        };

        write_system_files_batch(
            udid,
            ConnectionMode::Auto,
            &record.target_dir,
            &[(record.leaf.as_str(), data.as_slice())],
            &mut log,
        )
        .with_context(|| {
            format!(
                "Could not restore interrupted card artwork {}. The only known copy is at /var/mobile/Media/{}.",
                record.leaf, record.recovered
            )
        })?;

        let session = ActiveDeviceSession::open(Some(udid), ConnectionMode::Auto)
            .context("Could not reconnect to remove the temporary recovery copy")?;
        let afc = AfcClient::new(&session)
            .context("Could not open AFC to remove the temporary recovery copy")?;
        afc.remove_path(&record.recovered).with_context(|| {
            format!(
                "Card artwork was restored, but temporary file /var/mobile/Media/{} could not be removed",
                record.recovered
            )
        })?;
        finish_pending(&path);
        log(&format!(
            "Restored interrupted card artwork {} from its Media copy.",
            record.leaf
        ));
    }
    Ok(())
}

fn airlock_relpath(absolute: &str) -> Result<String> {
    let trimmed = absolute.trim_start_matches('/');
    let tail = trimmed.strip_prefix("var/mobile/").unwrap_or(trimmed);
    if tail.is_empty() || tail.split('/').any(|part| part == ".." || part == ".") {
        bail!("Invalid protected device path: {}", absolute);
    }
    Ok(format!("../../../{tail}"))
}

/// Move a protected file into Media, AFC-read it, and write the exact bytes
/// back before removing the temporary copy.
///
/// Returns `Ok(None)` only when the Books sync produced no recovered file,
/// which means the requested card artwork is not present. Errors leave a
/// recovery journal when a copy may still be in Media so it can be restored.
pub fn read_protected_file<L>(
    udid: &str,
    connection_mode: ConnectionMode,
    target_dir: &str,
    leaf: &str,
    mut log: L,
) -> Result<Option<Vec<u8>>>
where
    L: FnMut(&str),
{
    if !valid_leaf(leaf) {
        bail!("Card artwork name must be a plain file name");
    }
    if !valid_target_dir(target_dir) {
        bail!("Refusing to read outside the Wallet card directory: {target_dir}");
    }

    recover_pending_reads(udid, &mut log).context("Could not recover interrupted card read")?;

    let full = format!("{}/{}", target_dir.trim_end_matches('/'), leaf);
    let file_ident = airlock_relpath(&full)?;

    log(&format!("Reading {leaf} through the iPhone Books sync route..."));
    let session = ActiveDeviceSession::open(Some(udid), connection_mode)
        .context("Failed to open device session to read card artwork")?;
    let transport = session.transport;
    let afc = AfcClient::new(&session).context("Failed to open AFC to read card artwork")?;
    let removed = cleanup_airlift_staging(&afc, &mut log);
    if removed > 0 {
        log(&format!("Cleared {removed} leftover Airlift staging item(s)."));
        sleep(Duration::from_millis(400));
    }
    let snapshot =
        snapshot_books(&afc).context("Failed to snapshot iPhone Books state before card read")?;

    let token = generate_token();
    let source = format!("{SOURCE_PREFIX}{token}");
    let link_dest = format!("{LINK_PREFIX}{token}");
    let recovered = format!("{RECOVERED_PREFIX}{token}");
    let link_ident = format!("../../{source}/p0/p1/p2/link");
    let identifiers = vec![link_ident.clone(), file_ident];
    let destinations = vec![link_dest.clone(), recovered.clone()];
    let pending = PendingRead {
        udid: udid.to_string(),
        target_dir: target_dir.to_string(),
        leaf: leaf.to_string(),
        recovered: recovered.clone(),
    };
    let journal = remember_pending(&pending)
        .context("Could not create a recovery record before moving card artwork")?;

    enum Outcome {
        NotPresent,
        Read(Vec<u8>),
        Failed(anyhow::Error),
    }

    let outcome = match (|| -> Result<Outcome> {
        let archive = build_streaming_zip_archive(target_dir, b"cardface-extract")
            .context("Failed to build the Airlift read archive")?;
        stage_streaming_zip(&session, &source, &archive)
            .context("Failed to stage the Airlift read archive")?;
        let books_plist = build_books_plist(&identifiers)?;
        afc.make_directory_recursive("Books/Sync")?;
        afc.write_file("Books/Sync/Books.plist", &books_plist)?;
        let assets: Vec<(&str, &str)> = identifiers
            .iter()
            .zip(destinations.iter())
            .map(|(identifier, destination)| (identifier.as_str(), destination.as_str()))
            .collect();
        match sync_assets_via_airtraffic(udid, transport, &assets, &mut log) {
            Ok(()) => {}
            Err(err) => {
                return Ok(Outcome::Failed(
                    err.context("iPhone did not accept the card artwork read"),
                ));
            }
        }

        if !afc.exists(&recovered) {
            return Ok(Outcome::NotPresent);
        }
        let size = afc.file_size(&recovered).unwrap_or(0);
        if size == 0 || size > MAX_CARD_ASSET_BYTES {
            return Ok(Outcome::Failed(anyhow::anyhow!(
                "Exported {leaf} has an invalid size ({} bytes); leaving the Media copy at /var/mobile/Media/{}",
                size,
                recovered
            )));
        }
        Ok(match afc.read_file(&recovered) {
            Ok(data) if !data.is_empty() => Outcome::Read(data),
            Ok(_) => Outcome::Failed(anyhow::anyhow!(
                "Exported {leaf} was empty; leaving the Media copy at /var/mobile/Media/{recovered}"
            )),
            Err(err) => Outcome::Failed(err.context(format!(
                "AFC could not read exported {leaf}; leaving the Media copy at /var/mobile/Media/{recovered}"
            ))),
        })
    })() {
        Ok(outcome) => outcome,
        Err(err) => Outcome::Failed(err),
    };

    // Remove the staging symlink/tree and restore Books in every branch.
    let _ = afc.remove_path(&link_dest);
    let _ = afc.remove_tree(&source);
    let restore_result = restore_books(&afc, &snapshot);

    match outcome {
        Outcome::NotPresent => {
            let _ = afc.remove_path(&recovered);
            drop(afc);
            drop(session);
            finish_pending(&journal);
            restore_result.context("Failed to restore Books after card artwork was not present")?;
            Ok(None)
        }
        Outcome::Failed(err) => {
            let kept = afc.exists(&recovered);
            drop(afc);
            drop(session);
            if kept {
                // Preserve the journal and the Media copy for automatic recovery.
                return Err(err.context(format!(
                    "The original {leaf} may still be at /var/mobile/Media/{recovered}. Keep the phone connected and click Extract again to finish restoring it."
                )));
            }
            finish_pending(&journal);
            Err(match restore_result {
                Ok(()) => err,
                Err(restore_err) => err.context(format!(
                    "Additionally, Books state could not be restored: {restore_err:#}"
                )),
            })
        }
        Outcome::Read(data) => {
            drop(afc);
            drop(session);
            restore_result.context("Failed to restore Books before writing card artwork back")?;

            if let Err(err) = write_system_files_batch(
                udid,
                connection_mode,
                target_dir,
                &[(leaf, data.as_slice())],
                &mut log,
            ) {
                return Err(err.context(format!(
                    "The card artwork was read, but writing it back to iPhone failed. A full copy remains at /var/mobile/Media/{recovered}. Keep the phone connected and click Extract again to restore it automatically."
                )));
            }

            let cleanup_session = ActiveDeviceSession::open(Some(udid), connection_mode)
                .context("The card artwork was written back, but reconnecting to clean up failed")?;
            let cleanup_afc = AfcClient::new(&cleanup_session)
                .context("The card artwork was written back, but opening AFC for cleanup failed")?;
            if let Err(err) = cleanup_afc.remove_path(&recovered) {
                log(&format!(
                    "Card artwork was restored, but temporary Media copy {recovered} could not be removed: {err:#}"
                ));
            } else {
                finish_pending(&journal);
            }
            Ok(Some(data))
        }
    }
}
