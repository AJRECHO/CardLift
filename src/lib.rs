//! CardLift — a lightweight Windows GUI for reading Apple Wallet card
//! artwork from an iPhone over the Airlift/AirTraffic sync route.
//!
//! Core library exports:
//! - [`extract::extract_card_face`] — read a card face and save it as PNG/JPG/PDF.
//! - [`protected_read::read_protected_file`] — read any protected card asset
//!   through the Books-sync round trip.
//!
//! The Apple/AirTraffic/Airlift plumbing is adapted from the MIT-licensed
//! AirCard-Windows project; see `CREDITS.md` for attribution.

pub mod afc;
pub mod airlift;
pub mod airtraffic;
pub mod apple;
pub mod app;
pub mod card_hash;
pub mod device;
pub mod extract;
pub mod flasher;
pub mod i18n;
pub mod protected_read;
pub mod scanner;
