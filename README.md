<p align="center">
  <img src="assets/logo.png" width="120" alt="CardLift logo">
</p>

<h1 align="center">CardLift</h1>

<p align="center">
  <b>Apple Wallet Card Face Extractor for Windows (iOS 18+, No Jailbreak Required)</b><br>
  <sub>Native Windows client written in Rust · Powered by the <code>airlift</code> AirTraffic sync route</sub><br>
  <sub>无需越狱，在 Windows 上一键扫描并提取 iPhone Apple Wallet 钱包高清卡面图片（PNG / JPG / PDF）</sub>
</p>

---

## Compatibility

| iOS Version | Status | Notes |
| :--- | :--- | :--- |
| **iOS 18.0 – 27.0.1** | ✅ Supported | Full support for Wallet card scanning and artwork extraction |
| **iOS 27.2 beta 1 – beta 2** | ✅ Supported | Working |
| **iOS 27.2 beta 3+** | ❌ Patched | Apple patched the underlying `airlift` AirTraffic exploit; extraction will not work |

> [!IMPORTANT]
> Do not update to **iOS 27.2 beta 3 or newer** if you want to continue using CardLift. The underlying AirTraffic sync exploit was patched by Apple in beta 3.

---

## Features

- 🖼️ **High-Res Card Face Export:** Save Apple Wallet card artwork as **PNG** (highest available resolution), **JPG** (quality 92), or **PDF**.
- 📡 **Real-Time Card Detection:** Click **Start Scan**, open Apple Wallet on your iPhone, and tap any card to capture its hash automatically via `syslog_relay`.
- 📝 **Scanned Card History & Notes:** Captured cards and custom notes are saved locally (`%LOCALAPPDATA%\CardLift\cards.json`) and shown in the card dropdown.
- 📁 **One-Click Save Folder & Format:** Defaults to your `Downloads` folder with **PNG / JPG / PDF** quick-switch pills (clear the folder field to pick a path each time).
- 📶 **USB & WiFi Transport:** Scan card events and extract artwork over USB or a paired local WiFi connection.
- 🎨 **Light, Dark & System Themes:** Fresh sky-blue & white light theme, deep oceanic dark theme, and automatic Windows theme/titlebar sync.
- 🌐 **English / 简体中文 UI:** Defaults to Simplified Chinese on first launch; switch anytime from the top bar.
- ⚡ **100% Native & Lightweight:** Single standalone `CardLift.exe` (~7 MB) built with Rust + `egui`. No Python, no webview, no extra runtime.
- 🔄 **Crash-Safe & Reversible:** Snapshots Books state and keeps a recovery journal so the original card file is safely written back after reading.

---

## Requirements

- **Windows 10 / 11 (64-bit)**
- **Apple Mobile Device Support / 64-bit iTunes** (required for Apple device communication)
- A **Lightning or USB-C cable** for initial trust and pairing
- For **WiFi mode**, enable WiFi sync and keep both PC and iPhone on the **same local network**

---

## Installation

### Pre-built Executable
1. Download **`CardLift.exe`** from [Releases](https://github.com/AJRECHO/CardLift/releases).
2. Connect your iPhone via USB, unlock it, and tap **“Trust this Computer”** if prompted.
3. Run **`CardLift.exe`**. Once WiFi sync is enabled, future sessions can run without a cable.

---

## WiFi Connection Setup

1. Connect your iPhone via **USB** for the initial pairing.
2. In **Apple Devices** or **iTunes**, enable **Show this iPhone when on Wi-Fi** / **Sync with this iPhone over Wi-Fi**.
3. Apply the setting, and keep both your iPhone and PC on the **same local network**.
4. In CardLift, click **Refresh** and confirm the device lists a **WiFi** transport.
5. Disconnect the USB cable, click **Refresh** again, and select **WiFi** (`WiFi only`). Use **Auto** (`Auto (USB preferred)`) if you want automatic fallback.

> [!NOTE]
> When both USB and WiFi are available, **Auto** uses USB first and falls back to WiFi. To guarantee an end-to-end WiFi route, disconnect the USB cable, click **Refresh**, and select **WiFi only** — Apple's AirTraffic API selects its route by UDID rather than taking a transport parameter.

---

## How to Extract Wallet Card Artwork

1. Connect your iPhone over **USB** or paired **WiFi** and keep it **unlocked**.
2. Click **Start Scan**, then open **Apple Wallet** on your iPhone and tap the card you want — its hash is captured and filled in automatically. *(Optional: add a custom note and click **Save Note**, or pick a previously scanned card from the dropdown.)*
3. Check the **Save To** folder (defaults to `Downloads`) and choose **PNG**, **JPG**, or **PDF**.
4. Click **Extract Card Face** and keep the iPhone connected and unlocked until the right-hand **Extraction Progress** finishes (typically 10–30 seconds).
5. View the extracted artwork in the right-hand preview, or click **Open File** / **Show in Folder**.

> [!NOTE]
> **How reading works & crash recovery:** AFC cannot read protected pass directories directly, so CardLift temporarily relocates the card asset into `/var/mobile/Media` via Books/AirTraffic sync, reads it over AFC, writes it back to the original Wallet folder, restores the Books snapshot, and cleans up the temporary copy.  
> If the phone disconnects mid-way, **keep it connected and click Extract Card Face again** — CardLift reads its recovery journal (`%LOCALAPPDATA%\CardLift\pending-card-reads`) and automatically restores the original file first. Do not manually delete `/var/mobile/Media/airlift-recovered-*` or the journal.

---

## ⚠️ Troubleshooting & Driver Repair (If Nothing Works)

> [!TIP]
> **iPhone not detected, AirTraffic sync hangs, or extraction fails?**  
> Corrupted or conflicting Apple USB drivers on Windows are the #1 root cause.
> 1. Download and install **[3uTools](https://www.3u.com/)**.
> 2. **Disconnect your iPhone** from your PC.
> 3. In 3uTools, go to **Toolbox ➔ Repair Driver**.
> 4. Click **Repair Now** and wait for the Apple driver reinstallation to finish.
> 5. Reconnect your unlocked iPhone, tap **Trust**, and launch **CardLift**.

Other common messages:
- **Scan finds nothing:** Make sure the top status badge is green (**Ready**), the iPhone is unlocked, and you tap into the card inside **Apple Wallet**.
- **“This card has no PNG artwork on device. Extract it as PDF instead.”** — Switch the format pill to **PDF**.
- **“This card has no cardBackgroundCombined.pdf artwork...”** — Switch the format pill to **PNG** or **JPG**.
- **PDF preview unavailable:** PDFs are not rendered in-app; click **Open File** to view them.

---

## Building from Source

Prerequisites: [Rust toolchain](https://rustup.rs/) (stable).

```powershell
git clone https://github.com/AJRECHO/CardLift.git
cd CardLift

cargo test
cargo build --release
```

The compiled binary is written to `target\release\CardLift.exe` (with `assets/cardlift.ico` embedded via `build.rs`).

To regenerate the icon assets (requires Pillow):

```powershell
python assets/generate_logo.py
```

---

## Credits & License

CardLift is released under the **MIT License** — see [`LICENSE`](LICENSE) and [`CREDITS.md`](CREDITS.md).

- **[@Lumid-Off](https://github.com/Lumid-Off)** — [AirCard-Windows](https://github.com/Lumid-Off/AirCard-Windows) (MIT), from which the Apple device / AirTraffic / Airlift plumbing and syslog scanner were adapted.
- **[@mak5er](https://github.com/mak5er)** — original AirCard macOS app and exploit research.
- **[0xjohnny (@0xjohnnydev)](https://github.com/0xjohnnydev)** — [AirLift](https://github.com/0xjohnnydev/airlift) AirTraffic / ATAirlock sandbox escape and StreamingZip conduit.

Not affiliated with Apple Inc. Use only on devices you own.
