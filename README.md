<p align="center">
  <img src="assets/logo.png" width="132" alt="CardLift logo">
</p>

<h1 align="center">CardLift</h1>

<p align="center">
  <b>Extract Apple Wallet card face artwork (PNG / JPG / PDF) from iPhone on Windows — no jailbreak required.</b><br>
  <sub>无需越狱，在 Windows 上一键扫描并提取 iPhone Apple Wallet 钱包高清卡面图片（PNG / JPG / PDF）。</sub>
</p>

CardLift is a small, focused Apple Wallet card artwork extractor. Its Apple device /
AirTraffic / Airlift plumbing and the syslog card scanner are adapted from the
MIT-licensed [AirCard-Windows](https://github.com/Lumid-Off/AirCard-Windows)
project (see [`CREDITS.md`](CREDITS.md)); the two-column light/dark GUI, scan flow
integration, card notes, persistent save folder & format selector, and minimalist logo are original to CardLift.

---

## Features

- 🖼️ **Save Wallet card artwork** as **PNG** (highest available resolution), **JPG** (quality 92), or **PDF**.
- 📡 **Live card scan** — click **Start Scan**, open Apple Wallet on the iPhone and tap the card; its hash is captured from `com.apple.syslog_relay` and filled in automatically. Extraction can run while a scan is active.
- 🗂️ **Scanned card list & notes** — captured cards and custom notes are remembered under `%LOCALAPPDATA%\CardLift\cards.json` and can be picked from a dropdown later.
- 📱 **Device picker** with **Auto / USB / WiFi** connection segments, live status badge, and device details.
- 🎨 **Light / Dark / System themes** — defaults to a fresh sky-blue & white light palette, with one-click switching to deep oceanic dark mode or automatic Windows system theme detection (remembered in `settings.json`).
- 📁 **Saved output folder & format** — defaults to your `Downloads` folder with **PNG / JPG / PDF** quick-switch pills for one-click extraction (clear the folder field to prompt with a Save As dialog every time).
- 🔍 **In-app preview & right-column progress** — live **Extraction Progress** card above the preview, plus **Open File** / **Show in Folder** and a copyable log panel.
- 🌐 **English / 简体中文** interface, **defaults to 简体中文** on first launch (the choice is remembered).
- 🎴 **Custom minimalist logo & app icon** — generated from [`assets/generate_logo.py`](assets/generate_logo.py) (transparent Ghost Frame Lift design), embedded as the window icon and header mark.
- 📦 **Also usable as a Rust library** (`cardlift::extract::extract_card_face`).
- 🪶 **Small footprint**: a lightweight `egui` window, no webview, no Python, no runtime.

---

## Requirements

- **Windows 10 / 11 (64-bit)**
- **Apple Mobile Device Support / 64-bit iTunes** (required for iPhone communication)
- A Lightning or USB-C cable for the first pairing (USB or paired Wi-Fi afterwards)
- iPhone **unlocked** and **“Trust this Computer”** accepted

Supported iOS versions follow the upstream Airlift route: **iOS 18.0 – 27.0.1**
and **iOS 27.2 beta 1–2**. Apple patched the underlying AirTraffic sync exploit
in **iOS 27.2 beta 3+**, so extraction will not work there.

---

## Usage

1. Connect your iPhone (or use a paired Wi-Fi connection), **unlock it**, and tap
   **Trust** if prompted.
2. Launch **`CardLift.exe`**. The app scans for devices; click **Refresh**
   if your iPhone is not listed yet. The header badge turns green (**Ready**) once
   the selected device supports the chosen connection mode.
3. *(Optional)* Scan the card hash:
   - Click **Start Scan**.
   - On the iPhone, open **Apple Wallet** and tap the card you want.
   - CardLift parses the Wallet syslog event, shows a mint **Card captured** banner, fills the **Card Hash** field, and saves the card to the scanned-card list (you can also add a custom note). Click **Stop Scan** when done.
   - You can also paste a hash manually or pick a previously scanned card from the dropdown.
4. Check the **Save To** folder (defaults to `Downloads`; click **Choose...** to change or clear it to ask every time) and pick **PNG**, **JPG**, or **PDF**, then click **Extract Card Face**:
   - **PNG** — lossless copy of `cardBackgroundCombined@3x.png` if present, else
     `cardBackgroundCombined@2x.png`.
   - **JPG** — converted from the same PNG at quality 92.
   - **PDF** — copy of `cardBackgroundCombined.pdf`.
   If the chosen format is not on the device, the app tells you which format to
   try instead.
5. Keep the iPhone **connected and unlocked** until the app reports success
   (typically 10–30 seconds). The result appears in the right-hand preview with
   **Open File** / **Show in Folder** actions.

> [!NOTE]
> **Not strictly read-only.** AFC (the USB file bridge) cannot see protected
> directories, so extraction temporarily moves the card asset into
> `/var/mobile/Media` through the Books sync route, reads the exact bytes over
> AFC, writes them back to the original Wallet card directory, restores the
> Books state from a snapshot, and deletes the temporary copy. A crash-recovery
> journal is kept at `%LOCALAPPDATA%\CardLift\pending-card-reads`.

### If extraction is interrupted

If the phone disconnects mid-way, the error message points to a temporary copy
under `/var/mobile/Media/airlift-recovered-*`. **Keep the iPhone connected and
click Extract Card Face... again** — the app automatically restores the original
file first. Do not delete that temporary copy or the journal manually.

### Notes

- The current card face on the iPhone is what gets extracted (if you previously
  applied a custom skin with AirCard, the extracted image shows that skin).
- PDF files are not previewed in the app; use **Open File** to view them.
- Scanning and extraction each use their own worker thread, so extraction can
  start while the scan is still listening. Device refresh is paused while either
  one is busy.

---

## Building from source

Prerequisites: [Rust toolchain](https://rustup.rs/) (stable).

```powershell
# Clone the repository
git clone <your-fork-or-repo-url>
cd CardLift

# Run tests
cargo test

# Build the release binary
cargo build --release
```

The binary is written to `target\release\CardLift.exe`.

### Regenerating the logo

```powershell
python assets/generate_logo.py
```

Requires Pillow. This rewrites `assets/logo.png`, `assets/icon-128.png` and
`assets/cardlift.ico`; the PNG is embedded into the binary at compile
time for the window icon and header mark, and the `.ico` is embedded into the
Windows executable via `build.rs`.

### Using as a Rust library

```rust
use cardlift::extract::extract_card_face;
use cardlift::device::ConnectionMode;

fn main() -> anyhow::Result<()> {
    let card = extract_card_face(
        "<iphone-udid>",
        ConnectionMode::Auto,
        "<wallet-card-hash>",
        std::path::Path::new("card-face.png"),
        |step, total, msg| eprintln!("[{step}/{total}] {msg}"),
        |line| eprintln!("{line}"),
    )?;
    println!("Saved {} ({})", card.output_path.display(), card.source_asset);
    Ok(())
}
```

---

## Project structure

| Path | Purpose |
| --- | --- |
| `src/main.rs` | GUI entry point, window icon from the embedded logo |
| `src/app.rs` | Two-column light/dark GUI: device picker, card scan, hash input, save folder & format, right-column progress, preview, logs |
| `src/i18n.rs` | English / Simplified Chinese strings, `ThemeMode` (`System` / `Light` / `Dark` via Windows registry), and `AppSettings` persistence |
| `src/scanner.rs` | `syslog_relay` Wallet card scanner + saved-card list (from AirCard-Windows, MIT) |
| `src/extract.rs` | Card face extraction and PNG / JPG / PDF export |
| `src/protected_read.rs` | Books-sync read-back, temporary relocation and recovery journal |
| `src/card_hash.rs` | Wallet pass identifier spelling variants |
| `src/flasher.rs` | Minimal write-back helper (trimmed from AirCard-Windows) |
| `src/afc.rs`, `src/airlift.rs`, `src/airtraffic.rs`, `src/apple.rs`, `src/device.rs` | Apple device / AirTraffic plumbing (from AirCard-Windows, MIT) |
| `assets/logo.png`, `assets/icon-128.png`, `assets/cardlift.ico` | Generated brand assets |
| `assets/generate_logo.py` | Reproducible Pillow script that draws the logo |

---

## Troubleshooting

- **iPhone not detected or AirTraffic sync hangs** — the most common cause on
  Windows is a corrupted or conflicting Apple USB driver. Installing
  [3uTools](https://www.3u.com/) and running **Toolbox → Repair Driver**
  reinstalls the Apple driver stack; then reconnect and unlock the iPhone.
- **Scan finds nothing** — make sure a device is selected and the header badge is
  green, keep the iPhone unlocked, open **Wallet**, and tap the card (the event
  is emitted when the card detail view loads).
- **“This card has no PNG artwork on device. Extract it as PDF instead.”** — the
  card only ships a PDF asset; choose a `.pdf` file name.
- **“This card has no cardBackgroundCombined.pdf artwork...”** — the card has
  only PNG artwork; choose `.png` or `.jpg`.
- **“... is not present for this card identifier.”** — the app tried other
  identifier spellings automatically; if all are missing, the card has no such
  asset.
- **Recovery prompt mentioning `/var/mobile/Media/airlift-recovered-*`** — keep
  the phone connected and click **Extract Card Face...** again; the app restores
  the file before doing anything else.

---

## License

MIT — see [`LICENSE`](LICENSE). Upstream attribution and authorship details are
in [`CREDITS.md`](CREDITS.md).
