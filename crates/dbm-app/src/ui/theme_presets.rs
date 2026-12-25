use std::path::Path;
use std::sync::Arc;

use dbm_core::AppSettings;
use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::*;

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub primary: u32,
    pub primary_hover: u32,
    pub primary_active: u32,
    pub primary_foreground: u32,
    pub background: u32,
    pub sidebar: u32,
    pub secondary: u32,
    pub accent: u32,
    pub border: u32,
}

/// Curated accent & surface color theme preset for both Light and Dark modes.
#[derive(Debug, Clone, Copy)]
pub struct AccentPreset {
    pub id: &'static str,
    pub label_key: &'static str,
    /// Preview swatch color shown in Preferences.
    pub swatch_hex: u32,
    pub light: ThemePalette,
    pub dark: ThemePalette,
}

pub const ACCENT_PRESETS: &[AccentPreset] = &[
    AccentPreset {
        id: "default",
        label_key: "accent_default",
        swatch_hex: 0x18181B,
        light: ThemePalette {
            primary: 0x18181B,
            primary_hover: 0x27272A,
            primary_active: 0x09090B,
            primary_foreground: 0xFAFAFA,
            background: 0xFFFFFF,
            sidebar: 0xFAFAFA,
            secondary: 0xF4F4F5,
            accent: 0xF4F4F5,
            border: 0xE4E4E7,
        },
        dark: ThemePalette {
            primary: 0xFAFAFA,
            primary_hover: 0xE4E4E7,
            primary_active: 0xD4D4D8,
            primary_foreground: 0x18181B,
            background: 0x09090B,
            sidebar: 0x18181B,
            secondary: 0x27272A,
            accent: 0x27272A,
            border: 0x27272A,
        },
    },
    AccentPreset {
        id: "blue",
        label_key: "accent_blue",
        swatch_hex: 0x2563EB,
        light: ThemePalette {
            primary: 0x2563EB,
            primary_hover: 0x1D4ED8,
            primary_active: 0x1E40AF,
            primary_foreground: 0xFFFFFF,
            background: 0xFCFDFE,
            sidebar: 0xF1F6FD,
            secondary: 0xE7F0FC,
            accent: 0xDCE9FA,
            border: 0xCFE0F5,
        },
        dark: ThemePalette {
            primary: 0x3B82F6,
            primary_hover: 0x60A5FA,
            primary_active: 0x2563EB,
            primary_foreground: 0xFFFFFF,
            background: 0x0B1120,
            sidebar: 0x111A2E,
            secondary: 0x18253F,
            accent: 0x1E2F50,
            border: 0x243656,
        },
    },
    AccentPreset {
        id: "indigo",
        label_key: "accent_indigo",
        swatch_hex: 0x4F46E5,
        light: ThemePalette {
            primary: 0x4F46E5,
            primary_hover: 0x4338CA,
            primary_active: 0x3730A3,
            primary_foreground: 0xFFFFFF,
            background: 0xFDFDFF,
            sidebar: 0xF3F3FD,
            secondary: 0xE9E9FB,
            accent: 0xDFDFFA,
            border: 0xD2D3F4,
        },
        dark: ThemePalette {
            primary: 0x6366F1,
            primary_hover: 0x818CF8,
            primary_active: 0x4F46E5,
            primary_foreground: 0xFFFFFF,
            background: 0x0D0E1D,
            sidebar: 0x14162B,
            secondary: 0x1D203D,
            accent: 0x25294D,
            border: 0x2D3159,
        },
    },
    AccentPreset {
        id: "violet",
        label_key: "accent_violet",
        swatch_hex: 0x7C3AED,
        light: ThemePalette {
            primary: 0x7C3AED,
            primary_hover: 0x6D28D9,
            primary_active: 0x5B21B6,
            primary_foreground: 0xFFFFFF,
            background: 0xFEFDFE,
            sidebar: 0xF6F2FD,
            secondary: 0xEEE7FB,
            accent: 0xE5DBFA,
            border: 0xD9CBF4,
        },
        dark: ThemePalette {
            primary: 0x8B5CF6,
            primary_hover: 0xA78BFA,
            primary_active: 0x7C3AED,
            primary_foreground: 0xFFFFFF,
            background: 0x110C1D,
            sidebar: 0x1A132B,
            secondary: 0x251C3D,
            accent: 0x2F234D,
            border: 0x392B5B,
        },
    },
    AccentPreset {
        id: "emerald",
        label_key: "accent_emerald",
        swatch_hex: 0x059669,
        light: ThemePalette {
            primary: 0x059669,
            primary_hover: 0x047857,
            primary_active: 0x065F46,
            primary_foreground: 0xFFFFFF,
            background: 0xFCFEFD,
            sidebar: 0xF0FAF5,
            secondary: 0xE3F5EC,
            accent: 0xD4EFE2,
            border: 0xC2E6D5,
        },
        dark: ThemePalette {
            primary: 0x10B981,
            primary_hover: 0x34D399,
            primary_active: 0x059669,
            primary_foreground: 0x052E16,
            background: 0x091512,
            sidebar: 0x0F211C,
            secondary: 0x162E27,
            accent: 0x1D3B32,
            border: 0x24473D,
        },
    },
    AccentPreset {
        id: "teal",
        label_key: "accent_teal",
        swatch_hex: 0x0D9488,
        light: ThemePalette {
            primary: 0x0D9488,
            primary_hover: 0x0F766E,
            primary_active: 0x115E59,
            primary_foreground: 0xFFFFFF,
            background: 0xFCFEFE,
            sidebar: 0xEFFAFA,
            secondary: 0xE1F4F4,
            accent: 0xD2EEEE,
            border: 0xC0E4E4,
        },
        dark: ThemePalette {
            primary: 0x14B8A6,
            primary_hover: 0x2DD4BF,
            primary_active: 0x0D9488,
            primary_foreground: 0x042F2E,
            background: 0x091416,
            sidebar: 0x0F1F22,
            secondary: 0x162C30,
            accent: 0x1D393E,
            border: 0x24454B,
        },
    },
    AccentPreset {
        id: "rose",
        label_key: "accent_rose",
        swatch_hex: 0xE11D48,
        light: ThemePalette {
            primary: 0xE11D48,
            primary_hover: 0xBE123C,
            primary_active: 0x9F1239,
            primary_foreground: 0xFFFFFF,
            background: 0xFFFCFD,
            sidebar: 0xFDF2F5,
            secondary: 0xFCE6EC,
            accent: 0xF9D8E1,
            border: 0xF3C5D2,
        },
        dark: ThemePalette {
            primary: 0xF43F5E,
            primary_hover: 0xFB7185,
            primary_active: 0xE11D48,
            primary_foreground: 0xFFFFFF,
            background: 0x170C10,
            sidebar: 0x231319,
            secondary: 0x311B23,
            accent: 0x3F222D,
            border: 0x4E2B38,
        },
    },
    AccentPreset {
        id: "amber",
        label_key: "accent_amber",
        swatch_hex: 0xD97706,
        light: ThemePalette {
            primary: 0xD97706,
            primary_hover: 0xB45309,
            primary_active: 0x92400E,
            primary_foreground: 0xFFFFFF,
            background: 0xFFFEFC,
            sidebar: 0xFDF7EE,
            secondary: 0xFAEDDA,
            accent: 0xF5E1C4,
            border: 0xECD1AA,
        },
        dark: ThemePalette {
            primary: 0xF59E0B,
            primary_hover: 0xFBBF24,
            primary_active: 0xD97706,
            primary_foreground: 0x1C1917,
            background: 0x16110B,
            sidebar: 0x211910,
            secondary: 0x2E2316,
            accent: 0x3C2D1C,
            border: 0x4A3823,
        },
    },
];

pub fn find_accent_preset(id: &str) -> &'static AccentPreset {
    ACCENT_PRESETS
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(id.trim()))
        .unwrap_or(&ACCENT_PRESETS[0])
}

/// Return a 100% opaque version of the active theme background for modals, popups, and the root canvas.
pub fn solid_background(cx: &App) -> Hsla {
    let mut bg = cx.theme().background;
    bg.a = 1.0;
    bg
}

/// Apply Light/Dark base mode, selected accent + surface color theme, and translucent glass
/// surfaces (when a custom wallpaper is active) to GPUI's global `Theme` and its `ThemeTokens`.
pub fn apply_app_theme(settings: &AppSettings, cx: &mut App) {
    Theme::change(
        if settings.dark_mode {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );

    let preset = find_accent_preset(&settings.accent_theme);
    let has_bg = settings
        .background_image
        .as_deref()
        .is_some_and(|p| !p.trim().is_empty());

    let theme = cx.global_mut::<Theme>();

    if preset.id != "default" {
        let palette = if settings.dark_mode {
            preset.dark
        } else {
            preset.light
        };

        let primary: Hsla = rgb(palette.primary).into();
        let primary_hover: Hsla = rgb(palette.primary_hover).into();
        let primary_active: Hsla = rgb(palette.primary_active).into();
        let primary_fg: Hsla = rgb(palette.primary_foreground).into();

        theme.colors.primary = primary;
        theme.colors.primary_hover = primary_hover;
        theme.colors.primary_active = primary_active;
        theme.colors.primary_foreground = primary_fg;

        // Explicitly set button_primary* fields so gpui-component's Button::primary() adopts the accent theme.
        theme.colors.button_primary = primary;
        theme.colors.button_primary_hover = primary_hover;
        theme.colors.button_primary_active = primary_active;
        theme.colors.button_primary_foreground = primary_fg;

        theme.colors.ring = primary;
        theme.colors.background = rgb(palette.background).into();
        theme.colors.sidebar = rgb(palette.sidebar).into();
        theme.colors.secondary = rgb(palette.secondary).into();
        theme.colors.accent = rgb(palette.accent).into();
        theme.colors.border = rgb(palette.border).into();
        theme.colors.table = rgb(palette.background).into();
        theme.colors.table_even = rgb(palette.sidebar).into();
        theme.colors.table_head = rgb(palette.sidebar).into();
    }

    if has_bg {
        let ratio = (settings.background_opacity.min(100) as f32) / 100.0;
        let editor_alpha = (0.62 - ratio * 0.50).clamp(0.10, 0.62);
        let table_alpha = (0.58 - ratio * 0.48).clamp(0.08, 0.58);
        let table_even_alpha = (table_alpha + 0.05).min(0.65);
        let table_head_alpha = (table_alpha + 0.12).min(0.72);
        let sidebar_alpha = (0.78 - ratio * 0.46).clamp(0.28, 0.78);

        let base_bg = theme.colors.background;
        let base_sidebar = theme.colors.sidebar;

        theme.colors.background = base_bg.opacity(editor_alpha);
        theme.colors.sidebar = base_sidebar.opacity(sidebar_alpha);
        theme.colors.table = base_bg.opacity(table_alpha);
        theme.colors.table_even = base_sidebar.opacity(table_even_alpha);
        theme.colors.table_head = base_sidebar.opacity(table_head_alpha);
    }

    // Sync the code editor's own HighlightTheme background & gutter background so SQL Editor
    // adopts both the active theme surface color and translucency over custom wallpapers.
    let editor_bg = theme.colors.background;
    let mut hl = (*theme.highlight_theme).clone();
    hl.style.editor_background = Some(editor_bg);
    hl.style.editor_gutter_background = Some(if has_bg {
        gpui_kit::transparent_black()
    } else {
        editor_bg
    });
    theme.highlight_theme = Arc::new(hl);

    // Rebuild component design tokens so gpui-component's Button::primary(), Editor, DataTable, etc. reflect updates.
    theme.tokens = (&theme.colors).into();
}

/// Detect `ImageFormat` from file extension, falling back to magic-byte sniffing.
fn detect_image_format(path: &Path, bytes: &[u8]) -> Option<ImageFormat> {
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        match ext.to_ascii_lowercase().as_str() {
            "png" => return Some(ImageFormat::Png),
            "jpg" | "jpeg" => return Some(ImageFormat::Jpeg),
            "webp" => return Some(ImageFormat::Webp),
            "gif" => return Some(ImageFormat::Gif),
            "bmp" => return Some(ImageFormat::Bmp),
            "tif" | "tiff" => return Some(ImageFormat::Tiff),
            "ico" => return Some(ImageFormat::Ico),
            _ => {}
        }
    }

    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(ImageFormat::Webp)
    } else if bytes.starts_with(b"GIF8") {
        Some(ImageFormat::Gif)
    } else if bytes.starts_with(b"BM") {
        Some(ImageFormat::Bmp)
    } else {
        None
    }
}

/// Load a local wallpaper image from disk into a GPUI `Arc<Image>`.
pub fn load_background_image(path_str: &str) -> Result<Arc<Image>, String> {
    let path = Path::new(path_str);
    let bytes = std::fs::read(path).map_err(|e| format!("Failed to read image: {e}"))?;
    let format = detect_image_format(path, &bytes)
        .ok_or_else(|| "Unsupported image format (use PNG, JPG, WebP, GIF, or BMP)".to_string())?;
    Ok(Arc::new(Image::from_bytes(format, bytes)))
}
