# Credits & Upstream Attribution

CardLift is an independent, MIT-licensed project. Its Apple-device
plumbing and the protected-file read route were adapted from the
MIT-licensed **AirCard-Windows** project and its upstream research. The
original copyright and permission notices are preserved in [`LICENSE`](LICENSE).

## AirCard-Windows

- Repository: https://github.com/Lumid-Off/AirCard-Windows
- Author / maintainer: **[@Lumid-Off](https://github.com/Lumid-Off)**
- License: MIT
- Used in this project (copied or adapted, then trimmed for extraction only):
  - `src/apple.rs`, `src/device.rs`, `src/afc.rs`, `src/airlift.rs`,
    `src/airtraffic.rs` — Apple Mobile Device / AFC / AirTraffic / Airlift
    bindings and sync helpers, copied as-is.
  - `src/flasher.rs` — trimmed to `generate_token`, `write_system_file` and
    `write_system_files_batch` (used to write the card asset back).
  - `src/extract.rs` — card face extraction logic (PNG / JPG / PDF export).
  - `src/protected_read.rs` — Books-sync read-back and crash-recovery design
    (journal path changed to `%LOCALAPPDATA%\CardLift`).
  - `src/card_hash.rs` — Wallet pass identifier spelling variants.
  - `src/scanner.rs` — `com.apple.syslog_relay` Wallet card scanner and
    saved-card list (saved-card database moved to
    `%LOCALAPPDATA%\CardLift\cards.json`; hardware-dependent test
    stripped).

## Original research

- **[@mak5er](https://github.com/mak5er)** — original AirCard macOS app and
  exploit research.
- **[AirLift](https://github.com/0xjohnnydev/airlift)** by
  **[0xjohnny (@0xjohnnydev)](https://github.com/0xjohnnydev)** — original
  AirTraffic / ATAirlock sandbox escape and the StreamingZip conduit used by
  the Airlift FFI.

## This project

- `src/app.rs`, `src/i18n.rs`, `src/main.rs`, `src/lib.rs`,
  `assets/generate_logo.py` and the generated logo/icon files — new dark
  two-column GUI with integrated card scanning, bilingual strings, library/bin
  entry points, and brand artwork, original to CardLift (MIT).

This project is not affiliated with Apple Inc., Lumid-Off, mak5er, or
0xjohnnydev. Use it only on devices you own.
