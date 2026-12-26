use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use image::codecs::jpeg::JpegEncoder;

use crate::device::ConnectionMode;
use crate::protected_read::read_protected_file;
use crate::card_hash::card_hash_candidates;

const PREFERRED_PNG_ASSETS: [&str; 2] = [
    "cardBackgroundCombined@3x.png",
    "cardBackgroundCombined@2x.png",
];
const CARD_PDF_ASSET: &str = "cardBackgroundCombined.pdf";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardExportFormat {
    Png,
    Jpeg,
    Pdf,
}

impl CardExportFormat {
    pub fn from_path(path: &Path) -> Option<Self> {
        match path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_ascii_lowercase())
            .as_deref()
        {
            None | Some("") | Some("png") => Some(Self::Png),
            Some("jpg") | Some("jpeg") => Some(Self::Jpeg),
            Some("pdf") => Some(Self::Pdf),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExtractedCard {
    pub source_asset: String,
    pub output_path: PathBuf,
}

pub fn extract_card_face<F, L>(
    udid: &str,
    connection_mode: ConnectionMode,
    card_hash: &str,
    output_path: &Path,
    mut progress: F,
    mut log: L,
) -> Result<ExtractedCard>
where
    F: FnMut(usize, usize, &str),
    L: FnMut(&str),
{
    let format = CardExportFormat::from_path(output_path).with_context(|| {
        format!(
            "Unsupported card image format for {}. Choose PNG, JPG, or PDF.",
            output_path.display()
        )
    })?;

    let candidate_hashes = card_hash_candidates(card_hash);
    if candidate_hashes.is_empty() {
        bail!("Please enter a Wallet card hash before extracting its artwork.");
    }

    progress(1, 3, "Connecting to iPhone...");
    log(&format!(
        "Preparing to read Wallet card artwork for hash {}...",
        card_hash
    ));
    progress(2, 3, "Reading card artwork from iPhone...");

    let preferred_assets: &[&str] = match format {
        CardExportFormat::Pdf => {
            &[CARD_PDF_ASSET]
        }
        CardExportFormat::Png | CardExportFormat::Jpeg => &PREFERRED_PNG_ASSETS,
    };

    let mut found: Option<(&str, &str, Vec<u8>)> = None;
    'search: for hash_candidate in &candidate_hashes {
        let pkpass_dir = format!(
            "/var/mobile/Library/Passes/Cards/{}.pkpass",
            hash_candidate
        );
        if *hash_candidate != card_hash {
            log(&format!(
                "Trying Wallet card identifier variant {}...",
                hash_candidate
            ));
        }
        for asset in preferred_assets {
            match read_protected_file(
                udid,
                connection_mode,
                &pkpass_dir,
                asset,
                &mut log,
            ) {
                Ok(Some(data)) => {
                    found = Some((hash_candidate.as_str(), *asset, data));
                    break 'search;
                }
                Ok(None) => {
                    log(&format!(
                        "{} is not present for this card identifier.",
                        asset
                    ));
                }
                Err(err) => {
                    let rendered = format!("{err:#}");
                    if rendered.contains("missing from device download manifest") {
                        log(&format!(
                            "{} is not present for this card identifier.",
                            asset
                        ));
                    } else {
                        return Err(err).with_context(|| {
                            format!(
                                "Could not read {} from the Wallet card on iPhone",
                                asset
                            )
                        });
                    }
                }
            }
        }
    }

    let Some((_, source_asset, source_bytes)) = found else {
        match format {
            CardExportFormat::Png | CardExportFormat::Jpeg => bail!(
                "This card has no PNG artwork on device. Extract it as PDF instead."
            ),
            CardExportFormat::Pdf => bail!(
                "This card has no cardBackgroundCombined.pdf artwork. Choose PNG or JPG instead."
            ),
        }
    };

    progress(3, 3, "Saving card image...");
    let bytes_written = match format {
        CardExportFormat::Png => write_output_file(output_path, &source_bytes)?,
        CardExportFormat::Jpeg => {
            let jpeg = encode_card_jpeg(&source_bytes)
                .context("The card PNG artwork from the device could not be converted to JPEG")?;
            write_output_file(output_path, &jpeg)?
        }
        CardExportFormat::Pdf => write_output_file(output_path, &source_bytes)?,
    };

    log(&format!(
        "Saved card face from {} to {} ({:.1} KB)",
        source_asset,
        output_path.display(),
        bytes_written as f32 / 1024.0
    ));

    Ok(ExtractedCard {
        source_asset: source_asset.to_string(),
        output_path: output_path.to_path_buf(),
    })
}

fn encode_card_jpeg(png_bytes: &[u8]) -> Result<Vec<u8>> {
    let image = image::load_from_memory(png_bytes).context("Could not decode card artwork")?;
    let mut output = Vec::new();
    JpegEncoder::new_with_quality(&mut output, 92)
        .encode_image(&image)
        .context("Could not encode card artwork as JPEG")?;
    Ok(output)
}

fn write_output_file(path: &Path, data: &[u8]) -> Result<usize> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .with_context(|| format!("Could not create output directory {}", parent.display()))?;
    }
    let file_name = path
        .file_name()
        .context("Card image output path has no file name")?;
    let temporary = path.with_file_name(format!(
        ".{}.{}.tmp",
        file_name.to_string_lossy(),
        std::process::id()
    ));
    fs::write(&temporary, data)
        .with_context(|| format!("Could not write temporary card image {}", temporary.display()))?;
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(error).with_context(|| format!("Could not save card image {}", path.display()));
    }
    Ok(data.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
    use std::io::Cursor;

    #[test]
    fn format_is_derived_from_output_extension() {
        assert_eq!(
            CardExportFormat::from_path(Path::new("card.png")),
            Some(CardExportFormat::Png)
        );
        assert_eq!(
            CardExportFormat::from_path(Path::new("card")),
            Some(CardExportFormat::Png)
        );
        assert_eq!(
            CardExportFormat::from_path(Path::new("card.JPG")),
            Some(CardExportFormat::Jpeg)
        );
        assert_eq!(
            CardExportFormat::from_path(Path::new("card.jpeg")),
            Some(CardExportFormat::Jpeg)
        );
        assert_eq!(
            CardExportFormat::from_path(Path::new("card.pdf")),
            Some(CardExportFormat::Pdf)
        );
        assert_eq!(CardExportFormat::from_path(Path::new("card.bmp")), None);
    }

    #[test]
    fn jpeg_export_reencodes_png_artwork() {
        let mut source = RgbImage::from_pixel(8, 4, Rgb([220, 40, 30]));
        source.put_pixel(0, 0, Rgb([10, 200, 30]));
        let mut png = Vec::new();
        DynamicImage::ImageRgb8(source)
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();

        let jpeg = encode_card_jpeg(&png).expect("JPEG conversion failed");
        let decoded = image::load_from_memory(&jpeg).expect("JPEG could not be decoded");
        assert_eq!((decoded.width(), decoded.height()), (8, 4));
        assert!(jpeg.starts_with(&[0xff, 0xd8]));
    }

    #[test]
    fn jpeg_export_accepts_rgba_artwork() {
        let source = image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 20, 30, 128]));
        let mut png = Vec::new();
        DynamicImage::ImageRgba8(source)
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();

        let jpeg = encode_card_jpeg(&png).expect("RGBA JPEG conversion failed");
        let decoded = image::load_from_memory(&jpeg).expect("JPEG could not be decoded");
        assert_eq!((decoded.width(), decoded.height()), (4, 4));
    }

    #[test]
    fn output_write_replaces_existing_file() {
        let directory = std::env::temp_dir().join(format!(
            "cardface-card-extract-test-{}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("card.png");
        fs::write(&path, b"old").unwrap();

        assert_eq!(write_output_file(&path, b"new-card-bytes").unwrap(), 14);
        assert_eq!(fs::read(&path).unwrap(), b"new-card-bytes");
        let _ = fs::remove_dir_all(&directory);
    }
}
