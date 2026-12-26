//! Lightweight GUI for extracting Apple Wallet card artwork.
//!
//! Layout: a branded header with live status, two columns (controls on the
//! left, preview + logs on the right) over a soft vertical gradient.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::device::{ConnectionMode, DeviceInfo, list_connected_devices};
use crate::extract::{CardExportFormat, ExtractedCard, extract_card_face};
use crate::i18n::{AppSettings, ExportFormatPref, Language, ResolvedTheme, ThemeMode};
use crate::scanner::{
    SavedCard, is_meaningful_card_name, load_saved_cards, scan_syslog_for_cards, update_card_note,
};

#[derive(Clone, Copy)]
struct Palette {
    bg_top: egui::Color32,
    bg_bottom: egui::Color32,
    header: egui::Color32,
    footer: egui::Color32,
    card: egui::Color32,
    card_soft: egui::Color32,
    surface_btn: egui::Color32,
    btn_hover: egui::Color32,
    btn_active: egui::Color32,
    border: egui::Color32,
    border_soft: egui::Color32,
    card_shadow: egui::Color32,
    window_shadow: egui::Color32,
    text: egui::Color32,
    muted: egui::Color32,
    faint: egui::Color32,
    accent: egui::Color32,
    accent_soft: egui::Color32,
    on_accent: egui::Color32,
    mint: egui::Color32,
    mint_soft: egui::Color32,
    success: egui::Color32,
    error: egui::Color32,
    error_soft: egui::Color32,
    gold: egui::Color32,
    pill_bg: egui::Color32,
}

impl Palette {
    fn for_resolved(theme: ResolvedTheme) -> Self {
        match theme {
            ResolvedTheme::Light => Self::light(),
            ResolvedTheme::Dark => Self::dark(),
        }
    }

    /// Refined airy sky-blue & crisp white light palette with high-legibility ink text.
    const fn light() -> Self {
        use egui::Color32;
        Self {
            bg_top: Color32::from_rgb(246, 250, 255),
            bg_bottom: Color32::from_rgb(232, 243, 255),
            header: Color32::from_rgb(236, 245, 255),
            footer: Color32::from_rgb(242, 248, 255),
            card: Color32::from_rgb(255, 255, 255),
            card_soft: Color32::from_rgb(244, 248, 254),
            surface_btn: Color32::from_rgb(255, 255, 255),
            btn_hover: Color32::from_rgb(235, 244, 255),
            btn_active: Color32::from_rgb(218, 236, 254),
            border: Color32::from_rgb(198, 216, 238),
            border_soft: Color32::from_rgb(216, 230, 246),
            card_shadow: Color32::from_rgba_premultiplied(2, 7, 14, 16),
            window_shadow: Color32::from_rgba_premultiplied(3, 9, 17, 24),
            text: Color32::from_rgb(15, 23, 42),
            muted: Color32::from_rgb(51, 69, 94),
            faint: Color32::from_rgb(84, 102, 128),
            accent: Color32::from_rgb(26, 118, 232),
            accent_soft: Color32::from_rgb(232, 243, 255),
            on_accent: Color32::from_rgb(255, 255, 255),
            mint: Color32::from_rgb(11, 134, 122),
            mint_soft: Color32::from_rgb(230, 249, 245),
            success: Color32::from_rgb(18, 148, 102),
            error: Color32::from_rgb(210, 56, 82),
            error_soft: Color32::from_rgb(254, 238, 241),
            gold: Color32::from_rgb(214, 134, 12),
            pill_bg: Color32::from_rgb(238, 246, 255),
        }
    }

    /// High-contrast oceanic obsidian-navy dark palette.
    const fn dark() -> Self {
        use egui::Color32;
        Self {
            bg_top: Color32::from_rgb(10, 16, 26),
            bg_bottom: Color32::from_rgb(15, 25, 42),
            header: Color32::from_rgb(14, 22, 36),
            footer: Color32::from_rgb(11, 18, 30),
            card: Color32::from_rgb(22, 35, 56),
            card_soft: Color32::from_rgb(14, 23, 38),
            surface_btn: Color32::from_rgb(30, 46, 72),
            btn_hover: Color32::from_rgb(40, 61, 94),
            btn_active: Color32::from_rgb(50, 76, 116),
            border: Color32::from_rgb(50, 74, 108),
            border_soft: Color32::from_rgb(36, 56, 84),
            card_shadow: Color32::from_rgba_premultiplied(1, 4, 10, 108),
            window_shadow: Color32::from_rgba_premultiplied(1, 4, 10, 136),
            text: Color32::from_rgb(246, 250, 255),
            muted: Color32::from_rgb(192, 210, 234),
            faint: Color32::from_rgb(148, 170, 200),
            accent: Color32::from_rgb(54, 154, 255),
            accent_soft: Color32::from_rgb(24, 56, 92),
            on_accent: Color32::from_rgb(255, 255, 255),
            mint: Color32::from_rgb(45, 212, 191),
            mint_soft: Color32::from_rgb(17, 52, 56),
            success: Color32::from_rgb(52, 211, 153),
            error: Color32::from_rgb(251, 113, 133),
            error_soft: Color32::from_rgb(62, 26, 38),
            gold: Color32::from_rgb(251, 191, 36),
            pill_bg: Color32::from_rgb(24, 38, 60),
        }
    }
}

enum ExtractMessage {
    Progress {
        step: usize,
        total: usize,
        message: String,
    },
    Log(String),
    Done(Result<ExtractedCard, String>),
}

enum ScanMessage {
    CardFound { hash: String, name: String },
    Log(String),
    Done(Result<(), String>),
}

pub struct ExtractApp {
    language: Language,
    theme: ThemeMode,
    resolved_theme: ResolvedTheme,
    last_theme_check: Instant,
    titlebar_synced: bool,
    save_dir: String,
    export_format: ExportFormatPref,
    logo_texture: egui::TextureHandle,

    devices: Vec<DeviceInfo>,
    selected_udid: Option<String>,
    connection_mode: ConnectionMode,
    devices_loading: bool,
    device_rx: Option<Receiver<Result<Vec<DeviceInfo>, String>>>,

    card_hash: String,
    card_note: String,
    saved_cards: Vec<SavedCard>,
    scanning_syslog: bool,
    scan_stop_flag: Option<Arc<AtomicBool>>,
    scan_rx: Option<Receiver<ScanMessage>>,
    captured_hash: Option<String>,
    captured_name: Option<String>,

    extracting: bool,
    progress_step: usize,
    progress_total: usize,
    progress_msg: String,
    status_msg: String,
    logs: Vec<String>,
    task_rx: Option<Receiver<ExtractMessage>>,

    extracted_path: Option<PathBuf>,
    preview_image: Option<image::DynamicImage>,
    preview_texture: Option<egui::TextureHandle>,
    preview_note: Option<&'static str>,
}

impl ExtractApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = AppSettings::load();
        let language = settings.language;
        let theme = settings.theme;
        let resolved_theme = theme.resolve();
        setup_fonts(&cc.egui_ctx);
        setup_theme(&cc.egui_ctx, resolved_theme);

        let logo_texture = load_logo_texture(&cc.egui_ctx);

        let mut app = Self {
            language,
            theme,
            resolved_theme,
            last_theme_check: Instant::now(),
            titlebar_synced: false,
            save_dir: settings.save_dir,
            export_format: settings.export_format,
            logo_texture,
            devices: Vec::new(),
            selected_udid: None,
            connection_mode: ConnectionMode::Auto,
            devices_loading: false,
            device_rx: None,
            card_hash: String::new(),
            card_note: String::new(),
            saved_cards: load_saved_cards(),
            scanning_syslog: false,
            scan_stop_flag: None,
            scan_rx: None,
            captured_hash: None,
            captured_name: None,
            extracting: false,
            progress_step: 0,
            progress_total: 3,
            progress_msg: String::new(),
            status_msg: language.text("Ready").to_string(),
            logs: Vec::new(),
            task_rx: None,
            extracted_path: None,
            preview_image: None,
            preview_texture: None,
            preview_note: None,
        };
        app.refresh_devices(&cc.egui_ctx);
        app
    }

    fn persist_settings(&self) {
        AppSettings {
            language: self.language,
            theme: self.theme,
            save_dir: self.save_dir.clone(),
            export_format: self.export_format,
        }
        .save();
    }

    fn add_log(&mut self, line: String) {
        self.logs.push(line);
        if self.logs.len() > 400 {
            let overflow = self.logs.len() - 400;
            self.logs.drain(0..overflow);
        }
    }

    fn selected_device(&self) -> Option<&DeviceInfo> {
        self.selected_udid
            .as_ref()
            .and_then(|udid| self.devices.iter().find(|device| &device.udid == udid))
    }

    // ---------------------------------------------------------------- devices

    fn refresh_devices(&mut self, ctx: &egui::Context) {
        if self.devices_loading || self.extracting || self.scanning_syslog {
            return;
        }
        self.devices_loading = true;
        let scan_line = self.language.text("Scanning for devices...").to_string();
        self.add_log(scan_line);

        let (tx, rx) = channel();
        self.device_rx = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = list_connected_devices().map_err(|err| format!("{err:#}"));
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }

    fn poll_devices(&mut self) {
        if let Some(rx) = self.device_rx.take() {
            match rx.try_recv() {
                Ok(result) => {
                    self.devices_loading = false;
                    self.apply_device_result(result);
                }
                Err(TryRecvError::Empty) => {
                    self.device_rx = Some(rx);
                }
                Err(TryRecvError::Disconnected) => {
                    self.devices_loading = false;
                    let line = self
                        .language
                        .text("Device scan worker stopped unexpectedly.")
                        .to_string();
                    self.add_log(line);
                }
            }
        }
    }

    fn apply_device_result(&mut self, result: Result<Vec<DeviceInfo>, String>) {
        match result {
            Ok(devices) => {
                self.devices = devices;
                if self.devices.is_empty() {
                    self.selected_udid = None;
                    let line = self
                        .language
                        .text("No device found. Connect your iPhone via USB or paired Wi-Fi, unlock it, then click Refresh.")
                        .to_string();
                    self.add_log(line);
                } else {
                    let keep = self
                        .selected_udid
                        .as_ref()
                        .is_some_and(|udid| self.devices.iter().any(|device| &device.udid == udid));
                    if !keep {
                        self.selected_udid = self
                            .devices
                            .iter()
                            .find(|device| device.supports(self.connection_mode))
                            .or_else(|| self.devices.first())
                            .map(|device| device.udid.clone());
                    }
                    let line = self.selected_device().map(|device| {
                        format!(
                            "Found device: {} (iOS {}, {})",
                            device.name,
                            device.ios_version,
                            device.transport_summary()
                        )
                    });
                    if let Some(line) = line {
                        self.add_log(line);
                    }
                }
                self.status_msg = self.language.text("Ready").to_string();
            }
            Err(err) => {
                self.add_log(format!("Device scan failed: {err}"));
                self.status_msg = format!("{} {err}", self.language.text("Device scan failed:"));
            }
        }
    }

    // ------------------------------------------------------------------- scan

    fn toggle_scan(&mut self, ctx: &egui::Context) {
        let language = self.language;
        if self.scanning_syslog {
            if let Some(flag) = self.scan_stop_flag.take() {
                flag.store(true, Ordering::Relaxed);
            }
            self.scanning_syslog = false;
            self.scan_rx = None;
            let line = language.text("Syslog scanning stopped.").to_string();
            self.add_log(line.clone());
            self.status_msg = line;
            return;
        }

        let Some(device) = self.selected_device().cloned() else {
            self.status_msg = language.text("Select a device first.").to_string();
            return;
        };
        if !device.supports(self.connection_mode) {
            self.status_msg = language
                .text("Selected device does not support the selected connection mode.")
                .to_string();
            return;
        }

        let stop_flag = Arc::new(AtomicBool::new(false));
        self.scan_stop_flag = Some(Arc::clone(&stop_flag));
        self.scanning_syslog = true;
        self.captured_hash = None;
        self.captured_name = None;
        self.add_log("Initiating syslog monitor session...".to_string());
        self.status_msg = language
            .text("Scanning syslog... Open Wallet or tap your card on iPhone.")
            .to_string();

        let (tx, rx) = channel();
        self.scan_rx = Some(rx);
        let mode = self.connection_mode;
        let ctx = ctx.clone();

        thread::spawn(move || {
            let ctx_card = ctx.clone();
            let tx_card = tx.clone();
            let ctx_log = ctx.clone();
            let tx_log = tx.clone();
            let result = scan_syslog_for_cards(
                Some(&device.udid),
                mode,
                stop_flag,
                move |hash, name| {
                    let _ = tx_card.send(ScanMessage::CardFound { hash, name });
                    ctx_card.request_repaint();
                },
                move |msg| {
                    let _ = tx_log.send(ScanMessage::Log(msg));
                    ctx_log.request_repaint();
                },
            );
            let done = result.map_err(|err| format!("{err:#}"));
            let _ = tx.send(ScanMessage::Done(done));
            ctx.request_repaint();
        });
    }

    fn poll_scan(&mut self) {
        let mut messages = Vec::new();
        let mut disconnected = false;
        if let Some(rx) = &self.scan_rx {
            loop {
                match rx.try_recv() {
                    Ok(message) => messages.push(message),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }

        for message in messages {
            match message {
                ScanMessage::CardFound { hash, name } => {
                    self.card_hash = hash.clone();
                    self.captured_hash = Some(hash.clone());
                    let clean_name = if is_meaningful_card_name(&name) {
                        name.trim().to_string()
                    } else {
                        String::new()
                    };
                    self.captured_name = if clean_name.is_empty() {
                        None
                    } else {
                        Some(clean_name.clone())
                    };
                    self.saved_cards = load_saved_cards();
                    if !self.saved_cards.iter().any(|card| card.hash == hash) {
                        self.saved_cards.push(SavedCard {
                            hash: hash.clone(),
                            name: clean_name.clone(),
                            note: String::new(),
                        });
                    }
                    self.card_note = self
                        .saved_cards
                        .iter()
                        .find(|card| card.hash == hash)
                        .map(|card| card.note.clone())
                        .unwrap_or_default();
                    let line = if !self.card_note.trim().is_empty() {
                        format!(
                            "{} {} ({})",
                            self.language.text("Card captured:"),
                            self.card_note.trim(),
                            hash
                        )
                    } else if !clean_name.is_empty() {
                        format!(
                            "{} {} ({})",
                            self.language.text("Card captured:"),
                            clean_name,
                            hash
                        )
                    } else {
                        format!("{} {}", self.language.text("Card captured:"), hash)
                    };
                    self.add_log(line.clone());
                    self.status_msg = line;
                }
                ScanMessage::Log(line) => self.add_log(line),
                ScanMessage::Done(result) => {
                    self.scanning_syslog = false;
                    self.scan_stop_flag = None;
                    self.scan_rx = None;
                    match result {
                        Ok(()) => {
                            let line = self.language.text("Syslog scan finished.").to_string();
                            self.add_log(line.clone());
                            if !self.extracting {
                                self.status_msg = line;
                            }
                        }
                        Err(err) => {
                            self.add_log(format!("Syslog scan failed: {err}"));
                            if !self.extracting {
                                self.status_msg =
                                    format!("{}{err}", self.language.text("Error: "));
                            }
                        }
                    }
                }
            }
        }

        if disconnected && self.scanning_syslog {
            self.scanning_syslog = false;
            self.scan_stop_flag = None;
            self.scan_rx = None;
            let line = self
                .language
                .text("The syslog scan worker stopped unexpectedly.")
                .to_string();
            self.add_log(line);
            if !self.extracting {
                self.status_msg = self.language.text("Error: ").to_string();
            }
        }
    }

    // -------------------------------------------------------------- extraction

    fn poll_tasks(&mut self, ctx: &egui::Context) {
        let mut messages = Vec::new();
        let mut disconnected = false;
        if let Some(rx) = &self.task_rx {
            loop {
                match rx.try_recv() {
                    Ok(message) => messages.push(message),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }

        for message in messages {
            match message {
                ExtractMessage::Progress {
                    step,
                    total,
                    message,
                } => {
                    self.progress_step = step;
                    self.progress_total = total.max(1);
                    self.progress_msg = translate_progress(self.language, &message);
                }
                ExtractMessage::Log(line) => self.add_log(line),
                ExtractMessage::Done(Ok(card)) => {
                    self.extracting = false;
                    self.task_rx = None;
                    self.progress_step = self.progress_total;
                    self.progress_msg = self.language.text("Done").to_string();
                    self.status_msg = format!(
                        "{} {} ({})",
                        self.language.text("Extraction complete:"),
                        card.output_path.display(),
                        card.source_asset
                    );
                    self.extracted_path = Some(card.output_path.clone());
                    self.load_preview(ctx, &card.output_path);
                }
                ExtractMessage::Done(Err(err)) => {
                    self.extracting = false;
                    self.task_rx = None;
                    self.progress_msg.clear();
                    self.add_log(format!("Extraction failed: {err}"));
                    self.status_msg =
                        format!("{} {err}", self.language.text("Extraction failed:"));
                }
            }
        }

        if disconnected && self.extracting {
            self.extracting = false;
            self.task_rx = None;
            self.progress_msg.clear();
            let line = self
                .language
                .text("The extraction worker stopped unexpectedly.")
                .to_string();
            self.add_log(line);
            self.status_msg = self.language.text("Extraction failed").to_string();
        }
    }

    fn load_preview(&mut self, ctx: &egui::Context, path: &Path) {
        self.preview_image = None;
        self.preview_texture = None;
        self.preview_note = None;

        let is_pdf = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"));
        if is_pdf {
            self.preview_note = Some(
                self.language
                    .text("Preview is not available for PDF. Use Open File to view it."),
            );
            return;
        }

        match image::open(path) {
            Ok(image) => {
                let rgba = image.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                let texture = ctx.load_texture(
                    "card-face-preview",
                    color_image,
                    egui::TextureOptions::LINEAR,
                );
                self.preview_image = Some(image);
                self.preview_texture = Some(texture);
            }
            Err(_) => {
                self.preview_note = Some(
                    self.language
                        .text("Preview could not be loaded for this file."),
                );
            }
        }
    }

    fn start_extraction(&mut self, ctx: &egui::Context) {
        if self.extracting {
            return;
        }
        let language = self.language;

        let Some(device) = self.selected_device().cloned() else {
            self.status_msg = language.text("Select a device first.").to_string();
            return;
        };
        if !device.supports(self.connection_mode) {
            self.status_msg = language
                .text("Selected device does not support the selected connection mode.")
                .to_string();
            return;
        }

        let hash = self.card_hash.trim().to_string();
        if hash.is_empty() {
            self.add_log("Extraction failed: Target card hash is empty.".to_string());
            self.status_msg = language
                .text("Enter a Wallet card hash first.")
                .to_string();
            return;
        }

        let short_hash: String = hash
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric())
            .take(8)
            .collect();
        let ext = self.export_format.extension();
        let default_name = format!(
            "card-face-{}.{ext}",
            if short_hash.is_empty() {
                "card"
            } else {
                short_hash.as_str()
            }
        );

        let trimmed_dir = self.save_dir.trim();
        let output_path = if !trimmed_dir.is_empty() {
            let dir = PathBuf::from(trimmed_dir);
            if let Err(err) = std::fs::create_dir_all(&dir) {
                self.add_log(format!("Extraction failed: {err}"));
                self.status_msg = format!("{} {err}", language.text("Extraction failed:"));
                return;
            }
            dir.join(&default_name)
        } else {
            let Some(mut chosen) = rfd::FileDialog::new()
                .set_title(language.text("Save Card Face"))
                .add_filter(language.text("PNG image"), &["png"])
                .add_filter(language.text("JPEG image"), &["jpg", "jpeg"])
                .add_filter(language.text("Card PDF"), &["pdf"])
                .set_file_name(&default_name)
                .save_file()
            else {
                return;
            };
            if chosen.extension().is_none() {
                chosen.set_extension(ext);
            }
            chosen
        };
        if CardExportFormat::from_path(&output_path).is_none() {
            self.add_log(format!(
                "Extraction failed: Unsupported output format {}.",
                output_path.display()
            ));
            self.status_msg = language
                .text("Choose PNG, JPG, or PDF for the card image.")
                .to_string();
            return;
        }

        self.extracted_path = None;
        self.preview_image = None;
        self.preview_texture = None;
        self.preview_note = None;
        self.extracting = true;
        self.progress_step = 1;
        self.progress_total = 3;
        self.progress_msg = language.text("Connecting to iPhone...").to_string();
        self.status_msg = language.text("Extracting...").to_string();
        self.add_log(format!(
            "Starting card face extraction for hash: {} -> {} (UDID: {}, transport: {})",
            hash,
            output_path.display(),
            device.udid,
            self.connection_mode.label()
        ));

        let (tx, rx) = channel();
        self.task_rx = Some(rx);
        let mode = self.connection_mode;
        let ctx = ctx.clone();

        thread::spawn(move || {
            let ctx_progress = ctx.clone();
            let tx_progress = tx.clone();
            let progress = move |step: usize, total: usize, msg: &str| {
                let _ = tx_progress.send(ExtractMessage::Progress {
                    step,
                    total,
                    message: msg.to_string(),
                });
                ctx_progress.request_repaint();
            };

            let ctx_log = ctx.clone();
            let tx_log = tx.clone();
            let log = move |msg: &str| {
                let _ = tx_log.send(ExtractMessage::Log(msg.to_string()));
                ctx_log.request_repaint();
            };

            let result = extract_card_face(&device.udid, mode, &hash, &output_path, progress, log);
            let message = match result {
                Ok(card) => ExtractMessage::Done(Ok(card)),
                Err(err) => ExtractMessage::Done(Err(format!("{err:#}"))),
            };
            let _ = tx.send(message);
            ctx.request_repaint();
        });
    }

    // ------------------------------------------------------------------- UI

    fn palette(&self) -> Palette {
        Palette::for_resolved(self.resolved_theme)
    }

    fn top_bar(
        &mut self,
        ctx: &egui::Context,
        switch_language: &mut Option<Language>,
        switch_theme: &mut Option<ThemeMode>,
    ) {
        let language = self.language;
        let p = self.palette();
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(p.header)
                    .stroke(egui::Stroke::new(1.0_f32, p.border_soft))
                    .inner_margin(egui::Margin::symmetric(22, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    draw_logo(ui, &self.logo_texture, 42.0, 255);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("CardLift")
                                    .strong()
                                    .size(20.0)
                                    .color(p.text),
                            );
                            pill(
                                ui,
                                &format!("v{}", env!("CARGO_PKG_VERSION")),
                                p.accent,
                                p.accent_soft,
                            );
                        });
                        ui.label(
                            egui::RichText::new(language.text(
                                "Wallet card artwork extractor for iPhone — no jailbreak",
                            ))
                            .size(12.5)
                            .color(p.muted),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        language_switch(ui, language, switch_language, p);
                        ui.add_space(8.0);
                        theme_switch(ui, language, self.theme, switch_theme, p);
                        ui.add_space(10.0);
                        self.status_badge(ui, p);
                    });
                });
            });
    }

    fn status_badge(&self, ui: &mut egui::Ui, p: Palette) {
        let language = self.language;
        let (label, color) = if self.extracting {
            (language.text("Extracting..."), p.gold)
        } else if self.scanning_syslog {
            (language.text("Scanning"), p.mint)
        } else if self.devices.is_empty() {
            (language.text("Not connected"), p.faint)
        } else if self
            .selected_device()
            .is_some_and(|device| device.supports(self.connection_mode))
        {
            (language.text("Ready"), p.success)
        } else {
            (language.text("Unavailable"), p.error)
        };

        egui::Frame::new()
            .fill(p.pill_bg)
            .stroke(egui::Stroke::new(1.0_f32, p.border_soft))
            .corner_radius(20)
            .inner_margin(egui::Margin::symmetric(12, 5))
            .show(ui, |ui| {
                // Inside a right-to-left parent, adding label before dot puts dot on the left
                // while keeping the pill tightly wrapped to its content.
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(label).size(12.5).color(p.text));
                    status_dot(ui, color);
                });
            });
    }

    fn device_panel(&mut self, ui: &mut egui::Ui) {
        let language = self.language;
        let p = self.palette();
        card_frame(p).show(ui, |ui| {
            panel_heading(ui, language.text("iPhone Device"), p);
            ui.add_space(10.0);

            let mut next_udid = self.selected_udid.clone();
            let selected_label = self
                .selected_device()
                .map(|device| {
                    format!(
                        "{} · iOS {} · [{}]",
                        device.name,
                        device.ios_version,
                        device.transport_summary()
                    )
                })
                .unwrap_or_else(|| {
                    if self.devices_loading {
                        language.text("Scanning for devices...").to_string()
                    } else {
                        language.text("No device").to_string()
                    }
                });

            ui.horizontal(|ui| {
                let combo_enabled =
                    !self.devices.is_empty() && !self.devices_loading && !self.is_device_busy();
                ui.add_enabled_ui(combo_enabled, |ui| {
                    egui::ComboBox::from_id_salt("device_combo")
                        .selected_text(selected_label)
                        .width((ui.available_width() - 92.0).max(180.0))
                        .show_ui(ui, |ui| {
                            for device in &self.devices {
                                ui.selectable_value(
                                    &mut next_udid,
                                    Some(device.udid.clone()),
                                    format!(
                                        "{} · iOS {} · [{}]",
                                        device.name,
                                        device.ios_version,
                                        device.transport_summary()
                                    ),
                                );
                            }
                        });
                });

                let refresh_label = if self.devices_loading {
                    language.text("Refreshing...")
                } else {
                    language.text("Refresh")
                };
                let refresh_button = egui::Button::new(
                    egui::RichText::new(refresh_label)
                        .size(13.0)
                        .color(p.text),
                )
                .fill(p.surface_btn)
                .stroke(egui::Stroke::new(1.0_f32, p.border))
                .corner_radius(9)
                .min_size(egui::vec2(78.0, 30.0));
                if ui
                    .add_enabled(
                        !self.devices_loading && !self.is_device_busy(),
                        refresh_button,
                    )
                    .clicked()
                {
                    self.refresh_devices(ui.ctx());
                }
                if self.devices_loading {
                    ui.spinner();
                }
            });

            if next_udid != self.selected_udid {
                self.selected_udid = next_udid;
                let line = self
                    .selected_device()
                    .map(|device| format!("Selected device: {}", device.name));
                if let Some(line) = line {
                    self.add_log(line);
                }
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(language.text("Connection"))
                        .size(12.5)
                        .color(p.muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Right-to-left: add Wi-Fi first so the visual order is Auto | USB | WiFi.
                    for mode in [ConnectionMode::Wifi, ConnectionMode::Usb, ConnectionMode::Auto] {
                        let selected = self.connection_mode == mode;
                        let button = egui::Button::new(
                            egui::RichText::new(mode_short(language, mode))
                                .size(12.5)
                                .color(if selected { p.accent } else { p.muted }),
                        )
                        .fill(if selected { p.accent_soft } else { p.card_soft })
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            if selected {
                                p.accent.gamma_multiply(0.55)
                            } else {
                                p.border_soft
                            },
                        ))
                        .corner_radius(8)
                        .min_size(egui::vec2(54.0, 28.0));
                        if ui
                            .add_enabled(!self.is_device_busy(), button)
                            .on_hover_text(mode_long(language, mode))
                            .clicked()
                        {
                            self.connection_mode = mode;
                        }
                    }
                });
            });

            ui.add_space(8.0);
            if let Some(device) = self.selected_device() {
                ui.horizontal(|ui| {
                    status_dot(ui, p.success);
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · {} · iOS {} ({})",
                            device.name,
                            device.product_type,
                            device.ios_version,
                            device.build_version
                        ))
                        .size(12.5)
                        .color(p.muted),
                    );
                });
                if !device.supports(self.connection_mode) {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(language.text(
                            "Selected device does not support the selected connection mode.",
                        ))
                        .size(12.5)
                        .color(p.error),
                    );
                }
            } else if self.devices_loading {
                ui.horizontal(|ui| {
                    status_dot(ui, p.gold);
                    ui.label(
                        egui::RichText::new(language.text("Scanning for devices..."))
                            .size(12.5)
                            .color(p.muted),
                    );
                });
            } else {
                ui.label(
                    egui::RichText::new(language.text(
                        "No device found. Connect your iPhone via USB or paired Wi-Fi, unlock it, then click Refresh.",
                    ))
                    .size(12.5)
                    .color(p.muted),
                );
            }
        });
    }

    fn is_device_busy(&self) -> bool {
        self.extracting || self.scanning_syslog
    }

    fn extract_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let language = self.language;
        let p = self.palette();
        card_frame(p).show(ui, |ui| {
            panel_heading(ui, language.text("Card Artwork"), p);
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(language.text(
                    "Read the current card face from iPhone and save it as PNG, JPG, or PDF.",
                ))
                .size(12.5)
                .color(p.muted),
            );
            ui.add_space(10.0);

            // ---------------------------------------------------------- scan
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(language.text("Scan Cards"))
                        .strong()
                        .size(13.5)
                        .color(p.text),
                );
                if self.scanning_syslog {
                    ui.spinner();
                }
            });
            ui.add_space(6.0);

            let scan_can_start = !self.extracting
                && !self.devices_loading
                && self
                    .selected_device()
                    .is_some_and(|device| device.supports(self.connection_mode));
            let scan_enabled = self.scanning_syslog || scan_can_start;
            let scan_label = if self.scanning_syslog {
                language.text("Stop Scan")
            } else {
                language.text("Start Scan")
            };
            let (scan_fill, scan_fg) = if self.scanning_syslog {
                (p.error_soft, p.error)
            } else {
                (p.mint_soft, p.mint)
            };
            let scan_button = egui::Button::new(
                egui::RichText::new(scan_label)
                    .strong()
                    .size(13.5)
                    .color(scan_fg),
            )
            .fill(scan_fill)
            .stroke(egui::Stroke::new(1.0_f32, scan_fg.gamma_multiply(0.5)))
            .corner_radius(10)
            .min_size(egui::vec2(ui.available_width(), 36.0));
            let scan_clicked = ui
                .with_layout(egui::Layout::top_down_justified(egui::Align::Center), |ui| {
                    ui.add_enabled(scan_enabled, scan_button).clicked()
                })
                .inner;
            if scan_clicked {
                self.toggle_scan(ctx);
            }
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(language.text(
                    "Open Wallet and tap a card on iPhone while scanning — its hash is filled in automatically.",
                ))
                .size(12.0)
                .color(p.muted),
            );

            if let Some(hash) = self.captured_hash.clone() {
                ui.add_space(8.0);
                let display = self
                    .saved_cards
                    .iter()
                    .find(|card| card.hash == hash)
                    .map(|card| saved_card_label(card))
                    .unwrap_or_else(|| {
                        self.captured_name
                            .as_deref()
                            .filter(|name| is_meaningful_card_name(name))
                            .map(str::to_string)
                            .unwrap_or(hash)
                    });
                captured_banner(ui, language, &display, p);
            }

            ui.add_space(8.0);
            let mut choose: Option<String> = None;
            let saved_enabled = !self.saved_cards.is_empty() && !self.extracting;
            let selected_saved_label = self
                .saved_cards
                .iter()
                .find(|card| card.hash == self.card_hash.trim())
                .map(saved_card_label);
            let saved_text = if self.saved_cards.is_empty() {
                language.text("No scanned cards yet.").to_string()
            } else {
                selected_saved_label
                    .unwrap_or_else(|| language.text("Pick a scanned card...").to_string())
            };
            ui.add_enabled_ui(saved_enabled, |ui| {
                egui::ComboBox::from_id_salt("saved_cards_combo")
                    .selected_text(
                        egui::RichText::new(saved_text)
                            .size(12.5)
                            .color(if self.saved_cards.is_empty() {
                                p.faint
                            } else {
                                p.text
                            }),
                    )
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for card in &self.saved_cards {
                            let is_current = card.hash == self.card_hash.trim();
                            if ui
                                .selectable_label(is_current, saved_card_label(card))
                                .clicked()
                            {
                                choose = Some(card.hash.clone());
                            }
                        }
                    });
            });
            if let Some(hash) = choose {
                self.card_hash = hash.clone();
                self.card_note = self
                    .saved_cards
                    .iter()
                    .find(|card| card.hash == hash)
                    .map(|card| card.note.clone())
                    .unwrap_or_default();
                self.add_log(format!("Selected saved card: {hash}"));
            }

            // Compact inline note editor for the active card hash.
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let save_w = 82.0;
                let input_w = (ui.available_width() - save_w - 28.0).max(120.0);
                let can_note = !self.card_hash.trim().is_empty() && !self.extracting;
                let mut submit_note = false;
                ui.add_enabled_ui(can_note, |ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.card_note)
                            .hint_text(
                                egui::RichText::new(language.text("Add a note"))
                                    .color(p.faint),
                            )
                            .desired_width(input_w)
                            .margin(egui::Margin::symmetric(10, 6)),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        submit_note = true;
                    }
                });
                let save_btn = egui::Button::new(
                    egui::RichText::new(language.text("Save Note"))
                        .size(12.5)
                        .color(p.text),
                )
                .fill(p.surface_btn)
                .stroke(egui::Stroke::new(1.0_f32, p.border))
                .corner_radius(9)
                .min_size(egui::vec2(save_w, 29.0));
                if ui.add_enabled(can_note, save_btn).clicked() {
                    submit_note = true;
                }
                if submit_note {
                    let hash = self.card_hash.trim().to_string();
                    self.saved_cards = update_card_note(&hash, &self.card_note);
                    let line = language.text("Note saved.").to_string();
                    self.add_log(line);
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            // -------------------------------------------------- hash + extract
            ui.label(
                egui::RichText::new(language.text("Card Hash"))
                    .strong()
                    .size(13.5)
                    .color(p.text),
            );
            ui.add_space(5.0);
            ui.add_enabled_ui(!self.extracting, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.card_hash)
                        .hint_text(
                            egui::RichText::new(language.text("Paste the Wallet card hash"))
                                .color(p.faint),
                        )
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace)
                        .margin(egui::Margin::symmetric(10, 8)),
                );
            });
            ui.add_space(10.0);
            // ---------------------------------------------- save dir + format
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(language.text("Save To"))
                        .strong()
                        .size(13.5)
                        .color(p.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for fmt in [
                        ExportFormatPref::Pdf,
                        ExportFormatPref::Jpg,
                        ExportFormatPref::Png,
                    ] {
                        let selected = self.export_format == fmt;
                        let btn = egui::Button::new(
                            egui::RichText::new(fmt.label())
                                .size(12.0)
                                .color(if selected { p.accent } else { p.muted }),
                        )
                        .fill(if selected { p.accent_soft } else { p.card_soft })
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            if selected {
                                p.accent.gamma_multiply(0.55)
                            } else {
                                p.border_soft
                            },
                        ))
                        .corner_radius(7)
                        .min_size(egui::vec2(44.0, 24.0));
                        if ui.add_enabled(!self.extracting, btn).clicked() && !selected {
                            self.export_format = fmt;
                            self.persist_settings();
                        }
                    }
                });
            });
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                let browse_w = 78.0;
                let input_w = (ui.available_width() - browse_w - 28.0).max(120.0);
                let mut changed = false;
                ui.add_enabled_ui(!self.extracting, |ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.save_dir)
                            .hint_text(
                                egui::RichText::new(
                                    language.text("Leave empty to ask every time"),
                                )
                                .color(p.faint),
                            )
                            .desired_width(input_w)
                            .margin(egui::Margin::symmetric(10, 7)),
                    );
                    if resp.changed() {
                        changed = true;
                    }
                });
                if changed {
                    self.persist_settings();
                }

                let choose_btn = egui::Button::new(
                    egui::RichText::new(language.text("Choose..."))
                        .size(12.5)
                        .color(p.text),
                )
                .fill(p.surface_btn)
                .stroke(egui::Stroke::new(1.0_f32, p.border))
                .corner_radius(9)
                .min_size(egui::vec2(browse_w, 30.0));
                if ui.add_enabled(!self.extracting, choose_btn).clicked() {
                    let mut dialog =
                        rfd::FileDialog::new().set_title(language.text("Choose Save Folder"));
                    let cur = PathBuf::from(self.save_dir.trim());
                    if cur.is_dir() {
                        dialog = dialog.set_directory(&cur);
                    }
                    if let Some(folder) = dialog.pick_folder() {
                        self.save_dir = folder.display().to_string();
                        self.persist_settings();
                    }
                }
            });

            ui.add_space(10.0);
            let extract_label = if self.save_dir.trim().is_empty() {
                language.text("Extract Card Face...")
            } else {
                language.text("Extract Card Face")
            };
            let extract_button = egui::Button::new(
                egui::RichText::new(extract_label)
                    .strong()
                    .size(14.5)
                    .color(p.on_accent),
            )
            .fill(p.accent)
            .stroke(egui::Stroke::NONE)
            .corner_radius(10)
            .min_size(egui::vec2(ui.available_width(), 42.0));
            let extract_clicked = ui
                .with_layout(egui::Layout::top_down_justified(egui::Align::Center), |ui| {
                    ui.add_enabled(!self.extracting, extract_button).clicked()
                })
                .inner;
            if extract_clicked {
                self.start_extraction(ctx);
            }
        });
    }

    fn progress_panel(&self, ui: &mut egui::Ui) {
        let language = self.language;
        let p = self.palette();
        card_frame(p).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            panel_heading(ui, language.text("Extraction Progress"), p);
            ui.add_space(8.0);
            let fraction = if self.progress_total == 0 {
                0.0
            } else {
                self.progress_step as f32 / self.progress_total as f32
            };
            let clamped = fraction.clamp(0.0, 1.0);
            ui.add(
                egui::ProgressBar::new(clamped)
                    .desired_height(18.0)
                    .animate(self.extracting)
                    .corner_radius(7)
                    .fill(if clamped > 0.0 || self.extracting {
                        p.accent
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .text(if self.extracting {
                        self.progress_msg.as_str()
                    } else {
                        ""
                    }),
            );
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(&self.status_msg)
                        .strong()
                        .size(12.5)
                        .color(if self.extracting { p.accent } else { p.muted }),
                )
                .wrap(),
            );
            ui.add_space(3.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(language.text(
                        "Keep the iPhone connected and unlocked during extraction (usually 10–30 seconds).",
                    ))
                    .size(12.0)
                    .color(p.faint),
                )
                .wrap(),
            );
        });
    }

    fn preview_panel(&mut self, ui: &mut egui::Ui) {
        let language = self.language;
        let p = self.palette();
        card_frame(p).show(ui, |ui| {
            panel_heading(ui, language.text("Extracted Card Face"), p);
            ui.add_space(10.0);

            let Some(path) = self.extracted_path.clone() else {
                egui::Frame::new()
                    .fill(p.card_soft)
                    .stroke(egui::Stroke::new(1.0_f32, p.border_soft))
                    .corner_radius(12)
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.add_space(4.0);
                            draw_logo(ui, &self.logo_texture, 68.0, 210);
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(language.text("No extraction yet"))
                                    .strong()
                                    .size(14.0)
                                    .color(p.muted),
                            );
                            ui.label(
                                egui::RichText::new(
                                    language.text("Extracted artwork will be previewed here."),
                                )
                                .size(12.5)
                                .color(p.faint),
                            );
                            ui.add_space(4.0);
                        });
                    });
                return;
            };

            let ext = path
                .extension()
                .and_then(|extension| extension.to_str())
                .map(|extension| extension.to_ascii_uppercase())
                .unwrap_or_else(|| "PNG".to_string());
            ui.horizontal(|ui| {
                pill(ui, &ext, p.accent, p.accent_soft);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(path.display().to_string())
                            .size(12.0)
                            .color(p.muted),
                    )
                    .truncate(),
                );
            });
            ui.add_space(10.0);

            let has_preview = self.preview_texture.is_some() && self.preview_image.is_some();
            if has_preview {
                let (texture, image) = (
                    self.preview_texture.as_ref().unwrap(),
                    self.preview_image.as_ref().unwrap(),
                );
                let aspect = image.width() as f32 / image.height().max(1) as f32;
                let max_width = (ui.available_width() - 28.0).max(120.0);
                let width = max_width.min(260.0 * aspect);
                let height = width / aspect;
                egui::Frame::new()
                    .fill(p.card_soft)
                    .stroke(egui::Stroke::new(1.0_f32, p.border_soft))
                    .corner_radius(12)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.add(egui::Image::new((
                                texture.id(),
                                egui::vec2(width, height),
                            )));
                        });
                    });
            } else if let Some(note) = self.preview_note {
                egui::Frame::new()
                    .fill(p.card_soft)
                    .stroke(egui::Stroke::new(1.0_f32, p.border_soft))
                    .corner_radius(12)
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(egui::RichText::new(note).size(11.5).color(p.muted));
                    });
            }

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui
                    .add(secondary_button(language.text("Open File"), p))
                    .clicked()
                {
                    open_path_in_default_app(&path);
                }
                if ui
                    .add(secondary_button(language.text("Show in Folder"), p))
                    .clicked()
                {
                    reveal_path_in_folder(&path);
                }
            });
        });
    }

    fn tips_panel(&mut self, ui: &mut egui::Ui) {
        let language = self.language;
        let p = self.palette();
        card_frame(p).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            panel_heading(ui, language.text("Quick Tips"), p);
            ui.add_space(6.0);
            for tip in [
                "1. Pick a device and make sure it is unlocked and trusted.",
                "2. Start Scan first, then open Apple Wallet and tap a card to capture it (or paste a hash).",
                "3. Click Extract Card Face... and pick PNG, JPG, or PDF.",
            ] {
                ui.label(
                    egui::RichText::new(language.text(tip))
                        .size(12.5)
                        .color(p.muted),
                );
                ui.add_space(3.0);
            }
        });
    }

    fn log_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let language = self.language;
        let p = self.palette();
        card_frame(p).show(ui, |ui| {
            ui.horizontal(|ui| {
                panel_heading(ui, language.text("Logs"), p);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(small_button(language.text("Clear"), p)).clicked() {
                        self.logs.clear();
                    }
                    if ui.add(small_button(language.text("Copy"), p)).clicked() {
                        ctx.copy_text(self.logs.join("\n"));
                        let line = language.text("Logs copied.").to_string();
                        self.add_log(line);
                    }
                });
            });
            ui.add_space(8.0);
            egui::Frame::new()
                .fill(p.card_soft)
                .stroke(egui::Stroke::new(1.0_f32, p.border_soft))
                .corner_radius(10)
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .id_salt("log_scroll")
                        .auto_shrink([false, false])
                        .max_height(150.0)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            if self.logs.is_empty() {
                                ui.label(
                                    egui::RichText::new(language.text("No log entries yet."))
                                        .size(12.0)
                                        .color(p.faint),
                                );
                            } else {
                                for line in &self.logs {
                                    ui.label(
                                        egui::RichText::new(line)
                                            .monospace()
                                            .size(12.0)
                                            .color(p.muted),
                                    );
                                }
                            }
                        });
                });
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(language.text(
                    "Extraction reads the card artwork via the Books/AirTraffic route; the original file is moved temporarily and written back. Keep the iPhone connected.",
                ))
                .size(11.5)
                .color(p.faint),
            );
        });
    }
}

impl Drop for ExtractApp {
    fn drop(&mut self) {
        if let Some(flag) = self.scan_stop_flag.take() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

impl eframe::App for ExtractApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_devices();
        self.poll_scan();
        self.poll_tasks(ctx);

        if !self.titlebar_synced {
            self.titlebar_synced = sync_windows_titlebar(self.resolved_theme);
        }

        if self.theme == ThemeMode::System
            && self.last_theme_check.elapsed() >= Duration::from_secs(2)
        {
            self.last_theme_check = Instant::now();
            let current = self.theme.resolve();
            if current != self.resolved_theme {
                self.resolved_theme = current;
                setup_theme(ctx, self.resolved_theme);
                sync_windows_titlebar(self.resolved_theme);
            }
        }

        let p = self.palette();
        let mut switch_language: Option<Language> = None;
        let mut switch_theme: Option<ThemeMode> = None;
        self.top_bar(ctx, &mut switch_language, &mut switch_theme);

        egui::TopBottomPanel::bottom("footer")
            .frame(
                egui::Frame::new()
                    .fill(p.footer)
                    .stroke(egui::Stroke::new(1.0_f32, p.border_soft))
                    .inner_margin(egui::Margin::symmetric(22, 7)),
            )
            .show(ctx, |ui| {
                let language = self.language;
                ui.label(
                    egui::RichText::new(language.text(
                        "Plumbing adapted from AirCard-Windows (MIT) and AirLift.",
                    ))
                    .size(11.5)
                    .color(p.faint),
                );
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.bg_top)
                    .inner_margin(egui::Margin::symmetric(18, 14)),
            )
            .show(ctx, |ui| {
                paint_background(ui, p);
                egui::ScrollArea::vertical()
                    .id_salt("main_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let gap = 16.0;
                        let column_w = ((ui.available_width() - gap) * 0.5).max(280.0);
                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(
                                egui::vec2(column_w, 0.0),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    ui.set_min_width(column_w);
                                    ui.set_max_width(column_w);
                                    self.device_panel(ui);
                                    ui.add_space(12.0);
                                    self.extract_panel(ui, ctx);
                                },
                            );
                            ui.add_space(gap);
                            ui.allocate_ui_with_layout(
                                egui::vec2(column_w, 0.0),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    ui.set_min_width(column_w);
                                    ui.set_max_width(column_w);
                                    self.progress_panel(ui);
                                    ui.add_space(12.0);
                                    self.preview_panel(ui);
                                    ui.add_space(12.0);
                                    self.log_panel(ui, ctx);
                                    ui.add_space(12.0);
                                    self.tips_panel(ui);
                                },
                            );
                        });
                        ui.add_space(10.0);
                    });
            });

        if let Some(next) = switch_language {
            if next != self.language {
                self.language = next;
                self.persist_settings();
                let line = self.language.text("Language switched.").to_string();
                self.add_log(line);
            }
        }

        if let Some(next) = switch_theme {
            if next != self.theme {
                self.theme = next;
                self.resolved_theme = next.resolve();
                self.last_theme_check = Instant::now();
                setup_theme(ctx, self.resolved_theme);
                sync_windows_titlebar(self.resolved_theme);
                self.persist_settings();
                let line = self.language.text("Theme switched.").to_string();
                self.add_log(line);
            }
        }

        if self.extracting || self.devices_loading {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }
}

// ------------------------------------------------------------------ helpers

/// Build a 128x128 RGBA icon from the embedded logo for the window/taskbar.
pub fn app_icon() -> egui::IconData {
    let image = image::load_from_memory(include_bytes!("../assets/logo.png"))
        .expect("embedded logo asset must decode")
        .to_rgba8();
    let resized = image::imageops::resize(&image, 128, 128, image::imageops::FilterType::Lanczos3);
    egui::IconData {
        rgba: resized.into_raw(),
        width: 128,
        height: 128,
    }
}

fn load_logo_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let image = image::load_from_memory(include_bytes!("../assets/logo.png"))
        .expect("embedded logo asset must decode")
        .to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    ctx.load_texture(
        "cardface-logo",
        color_image,
        egui::TextureOptions::LINEAR,
    )
}

fn draw_logo(ui: &mut egui::Ui, texture: &egui::TextureHandle, size: f32, alpha: u8) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::from_white_alpha(alpha),
    );
}

fn card_frame(p: Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.card)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .shadow(egui::Shadow {
            offset: [0, 3],
            blur: 12,
            spread: 0,
            color: p.card_shadow,
        })
        .corner_radius(16)
        .inner_margin(egui::Margin::symmetric(16, 14))
}

fn panel_heading(ui: &mut egui::Ui, title: &str, p: Palette) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(4.0, 16.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 2, p.accent);
        ui.label(
            egui::RichText::new(title)
                .strong()
                .size(15.5)
                .color(p.text),
        );
    });
}

fn pill(ui: &mut egui::Ui, text: &str, fg: egui::Color32, bg: egui::Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(20)
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).strong().size(11.5).color(fg));
        });
}

fn status_dot(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    let center = rect.center();
    ui.painter()
        .circle_filled(center, 5.5, color.gamma_multiply(0.28));
    ui.painter().circle_filled(center, 3.5, color);
}

fn theme_switch(
    ui: &mut egui::Ui,
    language: Language,
    current: ThemeMode,
    out: &mut Option<ThemeMode>,
    p: Palette,
) {
    // Right-to-left parent layout: add Dark, Light, System so visual order is System | Light | Dark.
    for (mode, key) in [
        (ThemeMode::Dark, "Dark"),
        (ThemeMode::Light, "Light"),
        (ThemeMode::System, "System"),
    ] {
        let selected = current == mode;
        let button = egui::Button::new(
            egui::RichText::new(language.text(key))
                .size(12.5)
                .color(if selected { p.accent } else { p.muted }),
        )
        .fill(if selected { p.accent_soft } else { p.card_soft })
        .stroke(egui::Stroke::new(
            1.0_f32,
            if selected {
                p.accent.gamma_multiply(0.55)
            } else {
                p.border_soft
            },
        ))
        .corner_radius(16)
        .min_size(egui::vec2(46.0, 28.0));
        let resp = ui.add(button);
        let resp = if mode == ThemeMode::System {
            resp.on_hover_text(language.text("Follow Windows theme"))
        } else {
            resp
        };
        if resp.clicked() && !selected {
            *out = Some(mode);
        }
    }
}

fn language_switch(
    ui: &mut egui::Ui,
    current: Language,
    out: &mut Option<Language>,
    p: Palette,
) {
    // Right-to-left parent layout: add EN first so 中文 sits on the left.
    for (lang, label) in [
        (Language::English, "EN"),
        (Language::SimplifiedChinese, "中文"),
    ] {
        let selected = current == lang;
        let button = egui::Button::new(
            egui::RichText::new(label)
                .size(12.5)
                .color(if selected { p.on_accent } else { p.muted }),
        )
        .fill(if selected { p.accent } else { p.card_soft })
        .stroke(egui::Stroke::new(
            1.0_f32,
            if selected { p.accent } else { p.border_soft },
        ))
        .corner_radius(16)
        .min_size(egui::vec2(46.0, 28.0));
        if ui.add(button).clicked() && !selected {
            *out = Some(lang);
        }
    }
}

fn captured_banner(ui: &mut egui::Ui, language: Language, display: &str, p: Palette) {
    egui::Frame::new()
        .fill(p.mint_soft)
        .stroke(egui::Stroke::new(1.0_f32, p.mint.gamma_multiply(0.35)))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                status_dot(ui, p.mint);
                let label = format!("{} {}", language.text("Card captured:"), display);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(label).strong().size(13.0).color(p.text),
                    )
                    .truncate(),
                );
            });
        });
}

fn secondary_button(label: &str, p: Palette) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).size(13.0).color(p.text))
        .fill(p.surface_btn)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(9)
        .min_size(egui::vec2(108.0, 34.0))
}

fn small_button(label: &str, p: Palette) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).size(12.0).color(p.muted))
        .fill(p.surface_btn)
        .stroke(egui::Stroke::new(1.0_f32, p.border_soft))
        .corner_radius(7)
        .min_size(egui::vec2(50.0, 26.0))
}

fn mode_short(language: Language, mode: ConnectionMode) -> &'static str {
    match mode {
        ConnectionMode::Auto => language.text("Auto"),
        ConnectionMode::Usb => language.text("USB"),
        ConnectionMode::Wifi => language.text("WiFi"),
    }
}

fn mode_long(language: Language, mode: ConnectionMode) -> &'static str {
    match mode {
        ConnectionMode::Auto => language.text("Auto (USB preferred)"),
        ConnectionMode::Usb => language.text("USB only"),
        ConnectionMode::Wifi => language.text("WiFi only"),
    }
}

fn saved_card_label(card: &SavedCard) -> String {
    let note = card.note.trim();
    if !note.is_empty() {
        return format!("{note}  ·  {}", truncate_hash(&card.hash));
    }
    if is_meaningful_card_name(&card.name) {
        return format!("{}  ·  {}", card.name.trim(), truncate_hash(&card.hash));
    }
    card.hash.clone()
}

/// Sync the native Windows 10/11 title bar dark mode and caption color with
/// the app's resolved theme so the title bar is never stuck pure white.
#[cfg(windows)]
fn sync_windows_titlebar(theme: ResolvedTheme) -> bool {
    type EnumWindowsProc = unsafe extern "system" fn(isize, isize) -> i32;
    type EnumWindowsFn = unsafe extern "system" fn(EnumWindowsProc, isize) -> i32;
    type IsWindowVisibleFn = unsafe extern "system" fn(isize) -> i32;
    type GetWindowThreadProcessIdFn = unsafe extern "system" fn(isize, *mut u32) -> u32;
    type DwmSetWindowAttributeFn =
        unsafe extern "system" fn(isize, u32, *const std::ffi::c_void, u32) -> i32;

    struct FindState {
        pid: u32,
        hwnd: isize,
        is_visible: IsWindowVisibleFn,
        get_pid: GetWindowThreadProcessIdFn,
    }

    unsafe extern "system" fn enum_cb(hwnd: isize, lparam: isize) -> i32 {
        let state = unsafe { &mut *(lparam as *mut FindState) };
        if unsafe { (state.is_visible)(hwnd) } == 0 {
            return 1;
        }
        let mut win_pid: u32 = 0;
        unsafe { (state.get_pid)(hwnd, &mut win_pid) };
        if win_pid == state.pid {
            state.hwnd = hwnd;
            return 0;
        }
        1
    }

    unsafe {
        let Ok(user32) = libloading::Library::new("user32.dll") else {
            return false;
        };
        let Ok(dwmapi) = libloading::Library::new("dwmapi.dll") else {
            return false;
        };
        let Ok(enum_windows) = user32.get::<EnumWindowsFn>(b"EnumWindows\0") else {
            return false;
        };
        let Ok(is_visible) = user32.get::<IsWindowVisibleFn>(b"IsWindowVisible\0") else {
            return false;
        };
        let Ok(get_pid) =
            user32.get::<GetWindowThreadProcessIdFn>(b"GetWindowThreadProcessId\0")
        else {
            return false;
        };
        let Ok(dwm_set) = dwmapi.get::<DwmSetWindowAttributeFn>(b"DwmSetWindowAttribute\0") else {
            return false;
        };

        let mut state = FindState {
            pid: std::process::id(),
            hwnd: 0,
            is_visible: *is_visible,
            get_pid: *get_pid,
        };
        enum_windows(enum_cb, (&mut state as *mut FindState) as isize);
        if state.hwnd == 0 {
            return false;
        }

        let (dark_val, caption_rgb, text_rgb): (i32, u32, u32) = match theme {
            ResolvedTheme::Dark => (
                1,
                // COLORREF is 0x00BBGGRR -> rgb(14, 22, 36)
                (36 << 16) | (22 << 8) | 14,
                (255 << 16) | (250 << 8) | 246,
            ),
            ResolvedTheme::Light => (
                0,
                // COLORREF is 0x00BBGGRR -> rgb(236, 245, 255)
                (255 << 16) | (245 << 8) | 236,
                (42 << 16) | (23 << 8) | 15,
            ),
        };

        // DWMWA_USE_IMMERSIVE_DARK_MODE (20 on Win10 2004+/Win11, 19 on older Win10).
        let _ = dwm_set(
            state.hwnd,
            20,
            (&dark_val as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = dwm_set(
            state.hwnd,
            19,
            (&dark_val as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        // DWMWA_CAPTION_COLOR (35) & DWMWA_TEXT_COLOR (36) on Windows 11.
        let _ = dwm_set(
            state.hwnd,
            35,
            (&caption_rgb as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = dwm_set(
            state.hwnd,
            36,
            (&text_rgb as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        true
    }
}

#[cfg(not(windows))]
fn sync_windows_titlebar(_theme: ResolvedTheme) -> bool {
    true
}

fn truncate_hash(hash: &str) -> String {
    let count = hash.chars().count();
    if count <= 16 {
        return hash.to_string();
    }
    let head: String = hash.chars().take(10).collect();
    let tail: String = hash.chars().skip(count - 6).collect();
    format!("{head}…{tail}")
}

fn paint_background(ui: &egui::Ui, p: Palette) {
    let rect = ui.max_rect();
    let strips = 40;
    let painter = ui.painter();
    for i in 0..strips {
        let t0 = i as f32 / strips as f32;
        let t1 = (i + 1) as f32 / strips as f32;
        let top = rect.top() + rect.height() * t0;
        let bottom = rect.top() + rect.height() * t1 + 0.5;
        let color = lerp_color(
            (p.bg_top.r(), p.bg_top.g(), p.bg_top.b()),
            (p.bg_bottom.r(), p.bg_bottom.g(), p.bg_bottom.b()),
            (t0 + t1) * 0.5,
        );
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(rect.left(), top),
                egui::pos2(rect.right(), bottom),
            ),
            0,
            color,
        );
    }
}

fn lerp_color(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> egui::Color32 {
    let mix = |x: u8, y: u8| -> u8 {
        (x as f32 + (y as f32 - x as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    egui::Color32::from_rgb(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

fn translate_progress(language: Language, message: &str) -> String {
    match message {
        "Connecting to iPhone..." => language.text("Connecting to iPhone...").to_string(),
        "Reading card artwork from iPhone..." => language
            .text("Reading card artwork from iPhone...")
            .to_string(),
        "Saving card image..." => language.text("Saving card image...").to_string(),
        other => other.to_string(),
    }
}

fn open_path_in_default_app(path: &Path) {
    let _ = std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn();
}

fn reveal_path_in_folder(path: &Path) {
    let _ = std::process::Command::new("explorer.exe")
        .arg("/select,")
        .arg(path)
        .spawn();
}

fn setup_theme(ctx: &egui::Context, resolved: ResolvedTheme) {
    let p = Palette::for_resolved(resolved);
    // Explicitly pin egui's theme so OS theme changes never override our palette.
    let mut visuals = match resolved {
        ResolvedTheme::Light => {
            ctx.set_theme(egui::Theme::Light);
            egui::Visuals::light()
        }
        ResolvedTheme::Dark => {
            ctx.set_theme(egui::Theme::Dark);
            egui::Visuals::dark()
        }
    };
    visuals.panel_fill = p.bg_top;
    visuals.window_fill = p.card;
    visuals.extreme_bg_color = p.card_soft;
    visuals.faint_bg_color = p.card_soft;
    visuals.override_text_color = Some(p.text);
    visuals.widgets.noninteractive.bg_fill = p.card;
    visuals.widgets.noninteractive.weak_bg_fill = p.card_soft;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.border_soft);
    visuals.widgets.inactive.bg_fill = p.surface_btn;
    visuals.widgets.inactive.weak_bg_fill = p.surface_btn;
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    visuals.widgets.hovered.bg_fill = p.btn_hover;
    visuals.widgets.hovered.weak_bg_fill = p.btn_hover;
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, p.accent.gamma_multiply(0.65));
    visuals.widgets.active.bg_fill = p.btn_active;
    visuals.widgets.active.weak_bg_fill = p.btn_active;
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.widgets.open.bg_fill = p.accent_soft;
    visuals.widgets.open.weak_bg_fill = p.accent_soft;
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.selection.bg_fill = p.accent.gamma_multiply(0.24);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.window_stroke = egui::Stroke::new(1.0_f32, p.border);
    visuals.window_shadow = egui::Shadow {
        offset: [0, 6],
        blur: 16,
        spread: 0,
        color: p.window_shadow,
    };
    visuals.disabled_alpha = 0.68;
    visuals.widgets.inactive.corner_radius = 9.into();
    visuals.widgets.hovered.corner_radius = 9.into();
    visuals.widgets.active.corner_radius = 9.into();
    visuals.widgets.open.corner_radius = 9.into();
    visuals.widgets.noninteractive.corner_radius = 9.into();
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::new(13.5, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Monospace,
            egui::FontId::new(12.5, egui::FontFamily::Monospace),
        );
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
    });
}

/// Load Windows UI fonts (Segoe UI) plus a CJK fallback so Chinese labels
/// render without missing glyphs.
fn setup_fonts(ctx: &egui::Context) {
    let windows_dir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let fonts_dir = windows_dir.join("Fonts");

    let mut fonts = egui::FontDefinitions::default();

    if let Ok(segoe_bytes) = std::fs::read(fonts_dir.join("segoeui.ttf")) {
        fonts.font_data.insert(
            "segoe-ui".to_owned(),
            egui::FontData::from_owned(segoe_bytes).into(),
        );
        if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            prop.insert(0, "segoe-ui".to_owned());
        }
    }

    let cjk_candidates = [
        fonts_dir.join("msyh.ttc"),
        fonts_dir.join("msyh.ttf"),
        fonts_dir.join("Deng.ttf"),
        fonts_dir.join("simhei.ttf"),
        fonts_dir.join("simsun.ttc"),
        fonts_dir.join("simsunb.ttf"),
    ];

    if let Some(cjk_bytes) = cjk_candidates.iter().find_map(|path| std::fs::read(path).ok()) {
        fonts.font_data.insert(
            "windows-cjk".to_owned(),
            egui::FontData::from_owned(cjk_bytes).into(),
        );
        // Push CJK to the back as a fallback so Latin glyphs keep Segoe UI.
        if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            prop.push("windows-cjk".to_owned());
        }
        if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
            mono.push("windows-cjk".to_owned());
        }
    }

    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_font_renders_cjk_when_available() {
        let ctx = egui::Context::default();
        setup_fonts(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        ctx.fonts_mut(|fonts| {
            let w1 = fonts.glyph_width(&egui::FontId::proportional(14.0), 'A');
            let w2 = fonts.glyph_width(&egui::FontId::proportional(14.0), '中');
            assert!(w1 > 0.0);
            assert!(w2 > 0.0);
        });
    }

    #[test]
    fn embedded_logo_decodes_and_builds_icon() {
        let image = image::load_from_memory(include_bytes!("../assets/logo.png"))
            .expect("logo must decode");
        assert_eq!((image.width(), image.height()), (512, 512));
        let icon = app_icon();
        assert_eq!((icon.width, icon.height), (128, 128));
        assert_eq!(icon.rgba.len(), 128 * 128 * 4);
    }

    #[test]
    fn hash_truncation_is_compact() {
        assert_eq!(truncate_hash("short"), "short");
        let long = "mqBn1jWP87+oVvoYkZcAvATcqec=";
        let shown = truncate_hash(long);
        assert!(shown.starts_with("mqBn1jWP87"));
        assert!(shown.ends_with("cqec="));
        assert!(shown.chars().count() <= 17);
    }
}
