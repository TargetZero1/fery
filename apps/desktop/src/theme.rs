use gpui::{Hsla, rgb};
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

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub app_bg: Hsla,
    pub surface: Hsla,
    pub surface_alt: Hsla,
    pub header_bg: Hsla,
    pub border: Hsla,
    pub border_active: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_dim: Hsla,
    pub accent: Hsla,
    pub accent_bg: Hsla,
    pub row_sel: Hsla,
    pub row_alt: Hsla,
    pub dir_text: Hsla,
    pub success: Hsla,
    pub warn: Hsla,
    pub danger: Hsla,
    pub modal_backdrop: Hsla,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                app_bg: rgb(0x0b0f17).into(),
                surface: rgb(0x111827).into(),
                surface_alt: rgb(0x151e2e).into(),
                header_bg: rgb(0x172032).into(),
                border: rgb(0x263144).into(),
                border_active: rgb(0x3b82f6).into(),
                text: rgb(0xe5e7eb).into(),
                text_muted: rgb(0x94a3b8).into(),
                text_dim: rgb(0x64748b).into(),
                accent: rgb(0x3b82f6).into(),
                accent_bg: rgb(0x1d4ed8).into(),
                row_sel: rgb(0x1e3a8a).into(),
                row_alt: rgb(0x131b2b).into(),
                dir_text: rgb(0x60a5fa).into(),
                success: rgb(0x34d399).into(),
                warn: rgb(0xfbbf24).into(),
                danger: rgb(0xf87171).into(),
                modal_backdrop: gpui::hsla(222.0 / 360.0, 0.45, 0.04, 0.72),
            },
            ThemeMode::Light => Self {
                app_bg: rgb(0xf1f5f9).into(),
                surface: rgb(0xffffff).into(),
                surface_alt: rgb(0xf8fafc).into(),
                header_bg: rgb(0xe2e8f0).into(),
                border: rgb(0xcbd5e1).into(),
                border_active: rgb(0x2563eb).into(),
                text: rgb(0x0f172a).into(),
                text_muted: rgb(0x475569).into(),
                text_dim: rgb(0x64748b).into(),
                accent: rgb(0x2563eb).into(),
                accent_bg: rgb(0x1d4ed8).into(),
                row_sel: rgb(0xdbeafe).into(),
                row_alt: rgb(0xf8fafc).into(),
                dir_text: rgb(0x1d4ed8).into(),
                success: rgb(0x059669).into(),
                warn: rgb(0xb45309).into(),
                danger: rgb(0xdc2626).into(),
                modal_backdrop: gpui::hsla(220.0 / 360.0, 0.25, 0.15, 0.38),
            },
        }
    }
}
