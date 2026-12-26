//! Tiny two-language (English / Simplified Chinese) string table.
//!
//! English source strings double as lookup keys: `Language::text` returns the
//! input unchanged for English and the Chinese translation otherwise, falling
//! back to the input for strings without a translation.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    English,
    SimplifiedChinese,
}

impl Default for Language {
    fn default() -> Self {
        Self::SimplifiedChinese
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedTheme {
    Light,
    Dark,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::Light
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportFormatPref {
    Png,
    Jpg,
    Pdf,
}

impl Default for ExportFormatPref {
    fn default() -> Self {
        Self::Png
    }
}

impl ExportFormatPref {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Pdf => "pdf",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpg => "JPG",
            Self::Pdf => "PDF",
        }
    }
}

pub fn default_save_dir() -> String {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let downloads = PathBuf::from(profile).join("Downloads");
        if downloads.is_dir() {
            return downloads.display().to_string();
        }
    }
    String::new()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default = "default_save_dir")]
    pub save_dir: String,
    #[serde(default)]
    pub export_format: ExportFormatPref,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            theme: ThemeMode::default(),
            save_dir: default_save_dir(),
            export_format: ExportFormatPref::default(),
        }
    }
}

impl AppSettings {
    pub fn load() -> Self {
        if let Ok(contents) = fs::read_to_string(settings_path()) {
            if let Ok(settings) = serde_json::from_str::<Self>(&contents) {
                return settings;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = settings_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(contents) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, contents);
        }
    }
}

impl ThemeMode {
    /// Load the saved theme; defaults to fresh Light mode on first launch.
    pub fn load() -> Self {
        AppSettings::load().theme
    }

    /// Resolve `System` against the current OS light/dark preference.
    pub fn resolve(self) -> ResolvedTheme {
        match self {
            Self::Light => ResolvedTheme::Light,
            Self::Dark => ResolvedTheme::Dark,
            Self::System => detect_system_theme(),
        }
    }
}

/// Detect Windows app light/dark preference via `HKCU\...\Themes\Personalize\AppsUseLightTheme`
/// without spawning a console process. Falls back to Light if unreadable.
#[cfg(windows)]
pub fn detect_system_theme() -> ResolvedTheme {
    type RegGetValueW = unsafe extern "system" fn(
        hkey: isize,
        lp_sub_key: *const u16,
        lp_value: *const u16,
        dw_flags: u32,
        pdw_type: *mut u32,
        pv_data: *mut u8,
        pcb_data: *mut u32,
    ) -> i32;

    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;

    let sub_key: Vec<u16> =
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
            .encode_utf16()
            .collect();
    let value_name: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();

    unsafe {
        let Ok(lib) = libloading::Library::new("advapi32.dll") else {
            return ResolvedTheme::Light;
        };
        let Ok(reg_get_value) = lib.get::<RegGetValueW>(b"RegGetValueW\0") else {
            return ResolvedTheme::Light;
        };
        let mut data: u32 = 1;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let status = reg_get_value(
            HKEY_CURRENT_USER,
            sub_key.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast::<u8>(),
            &mut size,
        );
        if status == 0 && data == 0 {
            ResolvedTheme::Dark
        } else {
            ResolvedTheme::Light
        }
    }
}

#[cfg(not(windows))]
pub fn detect_system_theme() -> ResolvedTheme {
    ResolvedTheme::Light
}

pub fn save_settings(language: Language, theme: ThemeMode) {
    let mut settings = AppSettings::load();
    settings.language = language;
    settings.theme = theme;
    settings.save();
}

impl Language {
    /// Load the saved language; defaults to Simplified Chinese on first launch.
    pub fn load() -> Self {
        AppSettings::load().language
    }

    pub fn save(self) {
        let mut settings = AppSettings::load();
        settings.language = self;
        settings.save();
    }

    pub fn text(self, source: &'static str) -> &'static str {
        if self == Self::English {
            return source;
        }

        match source {
            // Header
            "CardLift" => "CardLift",
            "Wallet card artwork extractor for iPhone — no jailbreak" => {
                "iPhone 钱包卡面提取工具 — 无需越狱"
            }
            "Language switched." => "语言已切换。",
            "System" => "系统",
            "Follow Windows theme" => "跟随 Windows 系统浅色/深色主题",
            "Light" => "浅色",
            "Dark" => "深色",
            "Theme switched." => "主题已切换。",

            // Device panel
            "iPhone Device" => "iPhone 设备",
            "Refresh" => "刷新",
            "Refreshing..." => "正在刷新...",
            "Scanning for devices..." => "正在查找设备...",
            "No device" => "没有设备",
            "No device found. Connect your iPhone via USB or paired Wi-Fi, unlock it, then click Refresh." => {
                "未发现设备。请通过 USB 或已配对的 Wi-Fi 连接并解锁 iPhone，然后点击刷新。"
            }
            "Connection" => "连接方式",
            "Auto (USB preferred)" => "自动（优先 USB）",
            "USB only" => "仅 USB",
            "WiFi only" => "仅 WiFi",
            "Selected device does not support the selected connection mode." => {
                "所选设备不支持当前的连接方式。"
            }
            "Device scan failed:" => "设备扫描失败：",
            "Device scan worker stopped unexpectedly." => "设备扫描线程意外停止。",
            "Auto" => "自动",
            "USB" => "USB",
            "WiFi" => "WiFi",
            "Not connected" => "未连接",
            "Unavailable" => "不可用",
            "Scanning" => "扫描中",
            "Extracting..." => "正在提取...",

            // Scan section
            "Scan Cards" => "扫描卡片",
            "Start Scan" => "开始扫描",
            "Stop Scan" => "停止扫描",
            "Scanning syslog... Open Wallet or tap your card on iPhone." => {
                "正在监听 Wallet 日志…请先打开 iPhone 钱包，再点按卡片即可捕获。"
            }
            "Syslog scanning stopped." => "已停止扫描。",
            "Syslog scan finished." => "扫描已结束。",
            "Syslog scan failed:" => "扫描失败：",
            "Error: " => "错误：",
            "Card captured:" => "已捕获卡片：",
            "Unknown card" => "未知卡片",
            "No scanned cards yet." => "暂无已扫描的卡片",
            "Pick a scanned card..." => "选择已扫描的卡片…",
            "Add a note" => "添加备注",
            "Save Note" => "保存备注",
            "Note saved." => "备注已保存。",
            "Open Wallet and tap a card on iPhone while scanning — its hash is filled in automatically." => {
                "开始扫描后，打开 iPhone 钱包，点按卡片即可自动填入 Hash。"
            }
            "The syslog scan worker stopped unexpectedly." => "扫描线程意外停止。",

            // Preview panel
            "No extraction yet" => "还没有提取结果",
            "Extracted artwork will be previewed here." => "提取后的卡面会显示在这里。",

            // Extraction panel
            "Extraction Progress" => "提取进度",
            "Card Artwork" => "卡面提取",
            "Card Hash" => "卡片 Hash",
            "Paste the Wallet card hash" => "粘贴钱包卡片 Hash",
            "Extract Card Face" => "提取卡面照片",
            "Extract Card Face..." => "提取卡面照片...",
            "Save To" => "保存路径",
            "Choose..." => "选择...",
            "Choose Save Folder" => "选择保存文件夹",
            "Leave empty to ask every time" => "留空则每次提取时弹窗选择",
            "Read the current card face from iPhone and save it as PNG, JPG, or PDF." => {
                "从 iPhone 读取当前卡面，并保存为 PNG、JPG 或 PDF。"
            }
            "Keep the iPhone connected and unlocked during extraction (usually 10–30 seconds)." => {
                "提取期间请保持 iPhone 连接并解锁（通常需要 10–30 秒）。"
            }
            "Tip: Use AirCard's scan to get the card hash, or paste any Wallet pass identifier." => {
                "提示：可用 AirCard 扫描卡片获取 Hash，或直接粘贴钱包卡片标识符。"
            }
            "Select a device first." => "请先选择设备。",
            "Enter a Wallet card hash first." => "请先输入钱包卡片 Hash。",
            "Save Card Face" => "保存卡面",
            "PNG image" => "PNG 图片",
            "JPEG image" => "JPEG 图片",
            "Card PDF" => "卡面 PDF",
            "Choose PNG, JPG, or PDF for the card image." => "请选择 PNG、JPG 或 PDF 格式。",
            "Extraction failed:" => "提取失败：",
            "Extraction failed" => "提取失败",
            "Extraction complete:" => "提取完成：",
            "Done" => "完成",
            "Ready" => "就绪",
            "Connecting to iPhone..." => "正在连接 iPhone...",
            "Reading card artwork from iPhone..." => "正在从 iPhone 读取卡面...",
            "Saving card image..." => "正在保存卡面图片...",
            "The extraction worker stopped unexpectedly." => "提取线程意外停止。",

            // Preview panel
            "Extracted Card Face" => "已提取的卡面",
            "Open File" => "打开文件",
            "Show in Folder" => "在文件夹中显示",
            "Preview is not available for PDF. Use Open File to view it." => {
                "PDF 不支持预览，请点击“打开文件”查看。"
            }
            "Preview could not be loaded for this file." => "无法加载该文件的预览。",

            // Tips panel
            "Quick Tips" => "使用提示",
            "1. Pick a device and make sure it is unlocked and trusted." => {
                "1. 选择设备，并确保 iPhone 已解锁且已信任此电脑。"
            }
            "2. Start Scan first, then open Apple Wallet and tap a card to capture it (or paste a hash)." => {
                "2. 先点击“开始扫描”，再打开 iPhone 钱包，点按要提取的卡片即可扫描到（也可直接粘贴 Hash）。"
            }
            "3. Click Extract Card Face... and pick PNG, JPG, or PDF." => {
                "3. 点击“提取卡面照片...”并选择 PNG、JPG 或 PDF 保存。"
            }

            // Log panel
            "Logs" => "日志",
            "Copy" => "复制",
            "Clear" => "清空",
            "No log entries yet." => "暂无日志。",
            "Logs copied." => "已复制日志。",

            // Footer
            "Extraction reads the card artwork via the Books/AirTraffic route; the original file is moved temporarily and written back. Keep the iPhone connected." => {
                "提取会通过 Books/AirTraffic 临时搬运卡面并写回原文件，请保持 iPhone 连接。"
            }
            "Plumbing adapted from AirCard-Windows (MIT) and AirLift." => {
                "底层通道改编自 AirCard-Windows（MIT）与 AirLift。"
            }

            other => other,
        }
    }
}

fn settings_path() -> PathBuf {
    let local_app_data = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| r"C:\Users\Default\AppData\Local".to_string());
    PathBuf::from(local_app_data)
        .join("CardLift")
        .join("settings.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_language_is_simplified_chinese() {
        assert_eq!(Language::default(), Language::SimplifiedChinese);
    }

    #[test]
    fn translates_known_strings_and_falls_back() {
        assert_eq!(
            Language::English.text("Open File"),
            "Open File"
        );
        assert_eq!(
            Language::SimplifiedChinese.text("Open File"),
            "打开文件"
        );
        assert_eq!(
            Language::SimplifiedChinese.text("Untranslated technical detail"),
            "Untranslated technical detail"
        );
    }
}
