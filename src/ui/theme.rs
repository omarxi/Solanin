use crate::models::AppTheme;
use eframe::egui::{self, Color32, RichText, Rounding, Stroke};

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub bg_main: Color32,
    pub bg_panel: Color32,
    pub bg_card: Color32,
    pub bg_card_selected: Color32,
    pub bg_input: Color32,
    pub bg_button: Color32,
    pub bg_button_hover: Color32,
    pub border_subtle: Color32,
    pub border_hover: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub accent_primary: Color32,
    pub accent_primary_text: Color32,
    pub accent_green: Color32,
    pub accent_green_dark: Color32,
    pub accent_amber: Color32,
    pub accent_red: Color32,
    pub banner_bg: Color32,
    pub badge_bg: Color32,
    pub rounding_card: f32,
    pub rounding_btn: f32,
    pub rounding_modal: f32,
    pub stroke_width: f32,
    pub is_light: bool,
}

pub const ORIGINAL_PALETTE: ThemePalette = ThemePalette {
    bg_main: Color32::from_rgb(15, 17, 23),
    bg_panel: Color32::from_rgb(22, 25, 33),
    bg_card: Color32::from_rgb(29, 33, 43),
    bg_card_selected: Color32::from_rgb(35, 45, 65),
    bg_input: Color32::from_rgb(13, 15, 20),
    bg_button: Color32::from_rgb(39, 44, 57),
    bg_button_hover: Color32::from_rgb(51, 58, 74),
    border_subtle: Color32::from_rgb(46, 52, 66),
    border_hover: Color32::from_rgb(76, 86, 108),
    text_primary: Color32::from_rgb(236, 239, 246),
    text_muted: Color32::from_rgb(144, 153, 172),
    accent_primary: Color32::from_rgb(59, 130, 246),
    accent_primary_text: Color32::WHITE,
    accent_green: Color32::from_rgb(34, 197, 94),
    accent_green_dark: Color32::from_rgb(24, 160, 74),
    accent_amber: Color32::from_rgb(245, 158, 11),
    accent_red: Color32::from_rgb(220, 38, 38),
    banner_bg: Color32::from_rgb(27, 39, 64),
    badge_bg: Color32::from_rgb(38, 44, 58),
    rounding_card: 9.0,
    rounding_btn: 6.0,
    rounding_modal: 11.0,
    stroke_width: 1.0,
    is_light: false,
};

/// Pitch-black OLED obsidian midnight theme with electric indigo highlights.
pub const DARK_MIDNIGHT_PALETTE: ThemePalette = ThemePalette {
    bg_main: Color32::from_rgb(5, 6, 10),
    bg_panel: Color32::from_rgb(10, 12, 18),
    bg_card: Color32::from_rgb(15, 18, 26),
    bg_card_selected: Color32::from_rgb(23, 27, 46),
    bg_input: Color32::from_rgb(4, 5, 8),
    bg_button: Color32::from_rgb(22, 26, 38),
    bg_button_hover: Color32::from_rgb(33, 39, 58),
    border_subtle: Color32::from_rgb(30, 35, 52),
    border_hover: Color32::from_rgb(99, 102, 241),
    text_primary: Color32::from_rgb(240, 242, 250),
    text_muted: Color32::from_rgb(134, 142, 168),
    accent_primary: Color32::from_rgb(109, 114, 246),
    accent_primary_text: Color32::WHITE,
    accent_green: Color32::from_rgb(34, 197, 94),
    accent_green_dark: Color32::from_rgb(22, 163, 74),
    accent_amber: Color32::from_rgb(245, 158, 11),
    accent_red: Color32::from_rgb(225, 45, 65),
    banner_bg: Color32::from_rgb(18, 22, 42),
    badge_bg: Color32::from_rgb(22, 26, 40),
    rounding_card: 9.0,
    rounding_btn: 6.0,
    rounding_modal: 11.0,
    stroke_width: 1.0,
    is_light: false,
};

/// Clean, crisp daylight White (Light) theme with slate-900 typography.
pub const WHITE_PALETTE: ThemePalette = ThemePalette {
    bg_main: Color32::from_rgb(244, 247, 251),
    bg_panel: Color32::from_rgb(255, 255, 255),
    bg_card: Color32::from_rgb(255, 255, 255),
    bg_card_selected: Color32::from_rgb(235, 243, 255),
    bg_input: Color32::from_rgb(241, 245, 249),
    bg_button: Color32::from_rgb(232, 238, 246),
    bg_button_hover: Color32::from_rgb(218, 227, 238),
    border_subtle: Color32::from_rgb(209, 217, 228),
    border_hover: Color32::from_rgb(148, 163, 184),
    text_primary: Color32::from_rgb(15, 23, 42),
    text_muted: Color32::from_rgb(84, 98, 118),
    accent_primary: Color32::from_rgb(37, 99, 235),
    accent_primary_text: Color32::WHITE,
    accent_green: Color32::from_rgb(22, 163, 74),
    accent_green_dark: Color32::from_rgb(17, 134, 60),
    accent_amber: Color32::from_rgb(194, 110, 10),
    accent_red: Color32::from_rgb(204, 34, 46),
    banner_bg: Color32::from_rgb(229, 240, 255),
    badge_bg: Color32::from_rgb(235, 240, 247),
    rounding_card: 9.0,
    rounding_btn: 6.0,
    rounding_modal: 11.0,
    stroke_width: 1.0,
    is_light: true,
};

/// Soft warm cream light theme with terracotta/amber accents.
pub const WARM_SAND_PALETTE: ThemePalette = ThemePalette {
    bg_main: Color32::from_rgb(245, 240, 231),
    bg_panel: Color32::from_rgb(252, 249, 243),
    bg_card: Color32::from_rgb(255, 253, 248),
    bg_card_selected: Color32::from_rgb(248, 236, 218),
    bg_input: Color32::from_rgb(239, 232, 220),
    bg_button: Color32::from_rgb(235, 226, 212),
    bg_button_hover: Color32::from_rgb(224, 213, 195),
    border_subtle: Color32::from_rgb(212, 200, 181),
    border_hover: Color32::from_rgb(194, 98, 42),
    text_primary: Color32::from_rgb(41, 33, 25),
    text_muted: Color32::from_rgb(112, 98, 82),
    accent_primary: Color32::from_rgb(194, 98, 42),
    accent_primary_text: Color32::WHITE,
    accent_green: Color32::from_rgb(38, 140, 78),
    accent_green_dark: Color32::from_rgb(28, 114, 62),
    accent_amber: Color32::from_rgb(186, 112, 16),
    accent_red: Color32::from_rgb(196, 46, 46),
    banner_bg: Color32::from_rgb(246, 232, 212),
    badge_bg: Color32::from_rgb(237, 228, 214),
    rounding_card: 9.0,
    rounding_btn: 6.0,
    rounding_modal: 11.0,
    stroke_width: 1.0,
    is_light: true,
};

/// Calm Nord-inspired arctic slate blue theme with frost cyan highlights.
pub const NORDIC_FROST_PALETTE: ThemePalette = ThemePalette {
    bg_main: Color32::from_rgb(36, 41, 51),
    bg_panel: Color32::from_rgb(46, 52, 64),
    bg_card: Color32::from_rgb(53, 60, 74),
    bg_card_selected: Color32::from_rgb(64, 75, 94),
    bg_input: Color32::from_rgb(32, 37, 46),
    bg_button: Color32::from_rgb(67, 76, 94),
    bg_button_hover: Color32::from_rgb(78, 89, 110),
    border_subtle: Color32::from_rgb(76, 86, 106),
    border_hover: Color32::from_rgb(136, 192, 208),
    text_primary: Color32::from_rgb(236, 239, 244),
    text_muted: Color32::from_rgb(168, 179, 198),
    accent_primary: Color32::from_rgb(136, 192, 208),
    accent_primary_text: Color32::from_rgb(24, 30, 40),
    accent_green: Color32::from_rgb(118, 178, 122),
    accent_green_dark: Color32::from_rgb(94, 148, 98),
    accent_amber: Color32::from_rgb(235, 203, 139),
    accent_red: Color32::from_rgb(191, 97, 106),
    banner_bg: Color32::from_rgb(56, 68, 86),
    badge_bg: Color32::from_rgb(63, 72, 90),
    rounding_card: 9.0,
    rounding_btn: 6.0,
    rounding_modal: 11.0,
    stroke_width: 1.0,
    is_light: false,
};

/// Deep tactical charcoal theme with bold crimson command accents.
pub const CRIMSON_WAR_PALETTE: ThemePalette = ThemePalette {
    bg_main: Color32::from_rgb(17, 13, 16),
    bg_panel: Color32::from_rgb(24, 18, 22),
    bg_card: Color32::from_rgb(33, 25, 30),
    bg_card_selected: Color32::from_rgb(54, 28, 38),
    bg_input: Color32::from_rgb(13, 10, 12),
    bg_button: Color32::from_rgb(45, 34, 41),
    bg_button_hover: Color32::from_rgb(62, 46, 56),
    border_subtle: Color32::from_rgb(64, 46, 56),
    border_hover: Color32::from_rgb(225, 29, 72),
    text_primary: Color32::from_rgb(246, 237, 240),
    text_muted: Color32::from_rgb(166, 144, 154),
    accent_primary: Color32::from_rgb(225, 29, 72),
    accent_primary_text: Color32::WHITE,
    accent_green: Color32::from_rgb(34, 197, 94),
    accent_green_dark: Color32::from_rgb(22, 163, 74),
    accent_amber: Color32::from_rgb(245, 158, 11),
    accent_red: Color32::from_rgb(239, 68, 68),
    banner_bg: Color32::from_rgb(52, 24, 34),
    badge_bg: Color32::from_rgb(46, 33, 40),
    rounding_card: 9.0,
    rounding_btn: 6.0,
    rounding_modal: 11.0,
    stroke_width: 1.0,
    is_light: false,
};

/// Deep pine-slate theme with vibrant emerald accents.
pub const EMERALD_FOREST_PALETTE: ThemePalette = ThemePalette {
    bg_main: Color32::from_rgb(11, 19, 17),
    bg_panel: Color32::from_rgb(16, 27, 24),
    bg_card: Color32::from_rgb(22, 37, 33),
    bg_card_selected: Color32::from_rgb(26, 54, 45),
    bg_input: Color32::from_rgb(9, 15, 13),
    bg_button: Color32::from_rgb(30, 50, 44),
    bg_button_hover: Color32::from_rgb(40, 66, 58),
    border_subtle: Color32::from_rgb(41, 68, 59),
    border_hover: Color32::from_rgb(16, 185, 129),
    text_primary: Color32::from_rgb(234, 246, 241),
    text_muted: Color32::from_rgb(138, 168, 157),
    accent_primary: Color32::from_rgb(16, 185, 129),
    accent_primary_text: Color32::from_rgb(10, 22, 18),
    accent_green: Color32::from_rgb(34, 197, 94),
    accent_green_dark: Color32::from_rgb(22, 158, 72),
    accent_amber: Color32::from_rgb(245, 158, 11),
    accent_red: Color32::from_rgb(220, 53, 69),
    banner_bg: Color32::from_rgb(20, 47, 39),
    badge_bg: Color32::from_rgb(28, 48, 42),
    rounding_card: 9.0,
    rounding_btn: 6.0,
    rounding_modal: 11.0,
    stroke_width: 1.0,
    is_light: false,
};

/// Deep twilight violet theme with bright amethyst highlights.
pub const AMETHYST_PALETTE: ThemePalette = ThemePalette {
    bg_main: Color32::from_rgb(16, 13, 24),
    bg_panel: Color32::from_rgb(23, 19, 34),
    bg_card: Color32::from_rgb(31, 26, 46),
    bg_card_selected: Color32::from_rgb(46, 35, 72),
    bg_input: Color32::from_rgb(13, 10, 20),
    bg_button: Color32::from_rgb(42, 35, 62),
    bg_button_hover: Color32::from_rgb(57, 47, 84),
    border_subtle: Color32::from_rgb(58, 48, 82),
    border_hover: Color32::from_rgb(168, 85, 247),
    text_primary: Color32::from_rgb(242, 238, 250),
    text_muted: Color32::from_rgb(159, 148, 186),
    accent_primary: Color32::from_rgb(168, 85, 247),
    accent_primary_text: Color32::WHITE,
    accent_green: Color32::from_rgb(34, 197, 94),
    accent_green_dark: Color32::from_rgb(22, 163, 74),
    accent_amber: Color32::from_rgb(245, 158, 11),
    accent_red: Color32::from_rgb(239, 68, 68),
    banner_bg: Color32::from_rgb(42, 28, 68),
    badge_bg: Color32::from_rgb(42, 35, 60),
    rounding_card: 9.0,
    rounding_btn: 6.0,
    rounding_modal: 11.0,
    stroke_width: 1.0,
    is_light: false,
};

pub fn palette(theme: AppTheme) -> ThemePalette {
    match theme {
        AppTheme::Original => ORIGINAL_PALETTE,
        AppTheme::DarkMidnight => DARK_MIDNIGHT_PALETTE,
        AppTheme::White => WHITE_PALETTE,
        AppTheme::WarmSand => WARM_SAND_PALETTE,
        AppTheme::NordicFrost => NORDIC_FROST_PALETTE,
        AppTheme::CrimsonWar => CRIMSON_WAR_PALETTE,
        AppTheme::EmeraldForest => EMERALD_FOREST_PALETTE,
        AppTheme::Amethyst => AMETHYST_PALETTE,
    }
}

/// Picks crisp dark or white text based on perceived luminance of a button/fill color.
pub fn contrast_text(bg: Color32) -> Color32 {
    let lum = 0.299 * (bg.r() as f32) + 0.587 * (bg.g() as f32) + 0.114 * (bg.b() as f32);
    if lum > 155.0 {
        Color32::from_rgb(18, 22, 32)
    } else {
        Color32::WHITE
    }
}

pub fn apply_theme(ctx: &egui::Context, theme: AppTheme) {
    let p = palette(theme);

    ctx.options_mut(|o| {
        o.theme_preference = if p.is_light {
            egui::ThemePreference::Light
        } else {
            egui::ThemePreference::Dark
        };
    });
    ctx.set_theme(if p.is_light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });

    let mut visuals = if p.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.dark_mode = !p.is_light;
    visuals.window_fill = p.bg_main;
    visuals.panel_fill = p.bg_panel;
    visuals.extreme_bg_color = p.bg_input;
    visuals.faint_bg_color = p.bg_card;
    visuals.override_text_color = None;
    visuals.hyperlink_color = p.accent_primary;
    visuals.window_rounding = Rounding::same(p.rounding_modal);
    visuals.menu_rounding = Rounding::same(p.rounding_btn);
    visuals.window_stroke = Stroke::new(p.stroke_width, p.border_subtle);
    visuals.selection.bg_fill = p.accent_primary;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent_primary_text);

    let r_btn = Rounding::same(p.rounding_btn);
    let sw = p.stroke_width;

    visuals.widgets.noninteractive.bg_fill = p.bg_card;
    visuals.widgets.noninteractive.weak_bg_fill = p.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(sw, p.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.rounding = r_btn;

    visuals.widgets.inactive.bg_fill = p.bg_button;
    visuals.widgets.inactive.weak_bg_fill = p.bg_button;
    visuals.widgets.inactive.bg_stroke = Stroke::new(sw, p.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.rounding = r_btn;

    visuals.widgets.hovered.bg_fill = p.bg_button_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_button_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(sw, p.border_hover);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.rounding = r_btn;

    // Note: egui uses `widgets.active.fg_stroke.color` for `visuals.strong_text_color()`
    // (all `.strong()` labels without explicit color), so this MUST stay `p.text_primary`
    // for crisp contrast on every dark and light theme.
    visuals.widgets.active.bg_fill = p.bg_card_selected;
    visuals.widgets.active.weak_bg_fill = p.bg_card_selected;
    visuals.widgets.active.bg_stroke = Stroke::new(sw, p.accent_primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.active.rounding = r_btn;

    visuals.widgets.open.bg_fill = p.bg_button_hover;
    visuals.widgets.open.weak_bg_fill = p.bg_button_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(sw, p.border_hover);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.open.rounding = r_btn;

    if p.is_light {
        visuals.window_shadow = egui::epaint::Shadow {
            offset: egui::vec2(0.0, 6.0),
            blur: 16.0,
            spread: 0.0,
            color: Color32::from_rgba_unmultiplied(15, 23, 42, 34),
        };
        visuals.popup_shadow = egui::epaint::Shadow {
            offset: egui::vec2(0.0, 4.0),
            blur: 12.0,
            spread: 0.0,
            color: Color32::from_rgba_unmultiplied(15, 23, 42, 28),
        };
    }

    // Apply visuals & spacing to BOTH egui theme slots so switching between dark and
    // light themes takes effect immediately on the same frame with zero color bleed.
    ctx.set_visuals_of(egui::Theme::Dark, visuals.clone());
    ctx.set_visuals_of(egui::Theme::Light, visuals);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(13.0, 7.0);
        style.spacing.window_margin = egui::Margin::same(14.0);
    });
}

pub fn card_frame(p: ThemePalette, selected: bool) -> egui::Frame {
    let border_col = if selected {
        p.accent_primary
    } else {
        p.border_subtle
    };
    egui::Frame::none()
        .fill(if selected { p.bg_card_selected } else { p.bg_card })
        .stroke(Stroke::new(p.stroke_width, border_col))
        .rounding(Rounding::same(p.rounding_card))
        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
}

pub fn primary_button<'a>(p: ThemePalette, label: &'a str, fill: Color32) -> egui::Button<'a> {
    let text_col = if fill == p.accent_primary {
        p.accent_primary_text
    } else {
        contrast_text(fill)
    };
    egui::Button::new(RichText::new(label).color(text_col).strong())
        .fill(fill)
        .rounding(Rounding::same(p.rounding_btn))
}

pub fn badge_label(ui: &mut egui::Ui, p: ThemePalette, text: &str, color: Color32) {
    let bg_alpha = if p.is_light { 26 } else { 32 };
    let border_alpha = if p.is_light { 140 } else { 120 };
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), bg_alpha);
    egui::Frame::none()
        .fill(bg)
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), border_alpha),
        ))
        .rounding(Rounding::same(4.0))
        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(color));
        });
}

pub fn modal_frame(ctx: &egui::Context, p: ThemePalette, border: Color32) -> egui::Frame {
    egui::Frame::window(&ctx.style())
        .fill(p.bg_panel)
        .stroke(Stroke::new(p.stroke_width, border))
        .rounding(Rounding::same(p.rounding_modal))
        .inner_margin(egui::Margin::same(16.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_themes_roundtrip_serde_and_have_valid_palettes() {
        for &theme in AppTheme::ALL {
            let json = serde_json::to_string(&theme).unwrap();
            let parsed: AppTheme = serde_json::from_str(&json).unwrap();
            assert_eq!(parsed, theme);
            let p = palette(theme);
            assert!(!theme.label().is_empty());
            assert!(!theme.description().is_empty());
            let lum = 0.299 * p.bg_main.r() as f32
                + 0.587 * p.bg_main.g() as f32
                + 0.114 * p.bg_main.b() as f32;
            if p.is_light {
                assert!(lum > 180.0, "{theme:?} marked light but bg_main is dark");
            } else {
                assert!(lum < 80.0, "{theme:?} marked dark but bg_main is bright");
            }
        }
        // Removed pixel themes smoothly fall back to Original
        let legacy: AppTheme = serde_json::from_str("\"pixel_aoc\"").unwrap();
        assert_eq!(legacy, AppTheme::Original);
    }

    #[test]
    fn contrast_text_picks_readable_foreground() {
        assert_eq!(contrast_text(Color32::WHITE), Color32::from_rgb(18, 22, 32));
        assert_eq!(contrast_text(Color32::BLACK), Color32::WHITE);
        assert_eq!(
            contrast_text(WHITE_PALETTE.bg_button_hover),
            Color32::from_rgb(18, 22, 32)
        );
    }
}
