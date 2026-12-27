use gpui::{Hsla, hsla, rgb};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

pub fn ui_font() -> &'static str {
    #[cfg(target_os = "windows")]
    return "Segoe UI";
    #[cfg(target_os = "macos")]
    return ".AppleSystemUIFont";
    #[cfg(all(unix, not(target_os = "macos")))]
    return "Inter";
}

pub fn mono_font() -> &'static str {
    #[cfg(target_os = "windows")]
    return "Cascadia Mono";
    #[cfg(target_os = "macos")]
    return "SF Mono";
    #[cfg(all(unix, not(target_os = "macos")))]
    return "JetBrains Mono";
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub canvas: Hsla,
    pub sidebar_bg: Hsla,
    pub surface: Hsla,
    pub surface_elevated: Hsla,
    pub surface_hover: Hsla,
    pub header_bg: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_soft: Hsla,
    pub accent_text: Hsla,
    pub row_sel: Hsla,
    pub row_hover: Hsla,
    pub row_alt: Hsla,
    pub success: Hsla,
    pub success_soft: Hsla,
    pub warn: Hsla,
    pub warn_soft: Hsla,
    pub danger: Hsla,
    pub danger_soft: Hsla,
    pub purple: Hsla,
    pub cyan: Hsla,
    pub modal_backdrop: Hsla,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                canvas: rgb(0x090b0f).into(),
                sidebar_bg: rgb(0x0d1016).into(),
                surface: rgb(0x11151d).into(),
                surface_elevated: rgb(0x171c27).into(),
                surface_hover: hsla(220.0 / 360.0, 0.25, 0.90, 0.06),
                header_bg: rgb(0x0e121a).into(),
                border: hsla(220.0 / 360.0, 0.20, 0.90, 0.08),
                border_strong: hsla(220.0 / 360.0, 0.20, 0.90, 0.14),
                text: rgb(0xf1f5f9).into(),
                text_secondary: rgb(0xa3b0c4).into(),
                text_muted: rgb(0x707e94).into(),
                accent: rgb(0x3b82f6).into(),
                accent_hover: rgb(0x2563eb).into(),
                accent_soft: hsla(217.0 / 360.0, 0.91, 0.60, 0.16),
                accent_text: rgb(0x60a5fa).into(),
                row_sel: hsla(217.0 / 360.0, 0.91, 0.60, 0.15),
                row_hover: hsla(220.0 / 360.0, 0.25, 0.90, 0.045),
                row_alt: hsla(220.0 / 360.0, 0.25, 0.90, 0.018),
                success: rgb(0x34d399).into(),
                success_soft: hsla(160.0 / 360.0, 0.84, 0.45, 0.14),
                warn: rgb(0xfbbf24).into(),
                warn_soft: hsla(38.0 / 360.0, 0.92, 0.55, 0.14),
                danger: rgb(0xf87171).into(),
                danger_soft: hsla(0.0, 0.90, 0.65, 0.14),
                purple: rgb(0xa78bfa).into(),
                cyan: rgb(0x38bdf8).into(),
                modal_backdrop: hsla(222.0 / 360.0, 0.45, 0.03, 0.74),
            },
            ThemeMode::Light => Self {
                canvas: rgb(0xf1f5f9).into(),
                sidebar_bg: rgb(0xf8fafc).into(),
                surface: rgb(0xffffff).into(),
                surface_elevated: rgb(0xffffff).into(),
                surface_hover: hsla(220.0 / 360.0, 0.25, 0.15, 0.055),
                header_bg: rgb(0xf8fafc).into(),
                border: rgb(0xe2e8f0).into(),
                border_strong: rgb(0xcbd5e1).into(),
                text: rgb(0x0f172a).into(),
                text_secondary: rgb(0x475569).into(),
                text_muted: rgb(0x64748b).into(),
                accent: rgb(0x2563eb).into(),
                accent_hover: rgb(0x1d4ed8).into(),
                accent_soft: hsla(221.0 / 360.0, 0.83, 0.53, 0.10),
                accent_text: rgb(0x1d4ed8).into(),
                row_sel: hsla(221.0 / 360.0, 0.83, 0.53, 0.10),
                row_hover: hsla(220.0 / 360.0, 0.25, 0.15, 0.035),
                row_alt: rgb(0xf8fafc).into(),
                success: rgb(0x059669).into(),
                success_soft: hsla(160.0 / 360.0, 0.84, 0.39, 0.11),
                warn: rgb(0xb45309).into(),
                warn_soft: hsla(32.0 / 360.0, 0.95, 0.44, 0.11),
                danger: rgb(0xdc2626).into(),
                danger_soft: hsla(0.0, 0.84, 0.50, 0.10),
                purple: rgb(0x7c3aed).into(),
                cyan: rgb(0x0284c7).into(),
                modal_backdrop: hsla(220.0 / 360.0, 0.25, 0.12, 0.42),
            },
        }
    }

    pub fn protocol_color(&self, proto: &str) -> (Hsla, Hsla) {
        match proto {
            "SFTP" => (self.success, self.success_soft),
            "S3" | "R2" | "B2" | "MINIO" => (self.warn, self.warn_soft),
            "GCS" => (self.cyan, self.accent_soft),
            "AZBLOB" => (self.accent_text, self.accent_soft),
            "DAV" | "WEBDAV" => (self.purple, self.surface_hover),
            _ => (self.text_secondary, self.surface_hover),
        }
    }
}
