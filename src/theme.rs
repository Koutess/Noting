use eframe::egui;
use crate::config::ThemeConfig;

pub const PRESETS: &[(&str, bool, [u8; 3])] = &[
    ("Noting", true, [0x6C, 0x5C, 0xE7]),
    ("Dracula", true, [0xBD, 0x93, 0xF9]),
    ("Nord", true, [0x88, 0xC0, 0xD0]),
    ("Solarized", false, [0x26, 0x8B, 0xD2]),
    ("Gruvbox", true, [0xFA, 0xB2, 0x7F]),
];

pub fn accent_color(t: &ThemeConfig) -> egui::Color32 {
    egui::Color32::from_rgb(t.accent[0], t.accent[1], t.accent[2])
}

pub fn apply(ctx: &egui::Context, t: &ThemeConfig) {
    let mut v = if t.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let accent = accent_color(t);

    v.selection.bg_fill = accent.gamma_multiply(0.85);
    v.selection.stroke.color = egui::Color32::WHITE;
    v.widgets.hovered.bg_fill = accent.gamma_multiply(0.35);
    v.widgets.hovered.weak_bg_fill = accent.gamma_multiply(0.15);
    v.widgets.active.bg_fill = accent;
    v.hyperlink_color = accent;

    v.panel_fill = if t.is_dark {
        egui::Color32::from_rgb(0x18, 0x18, 0x1F)
    } else {
        egui::Color32::from_rgb(0xFB, 0xFC, 0xFE)
    };
    v.window_fill = v.panel_fill;
    v.extreme_bg_color = if t.is_dark {
        egui::Color32::from_rgb(0x12, 0x12, 0x18)
    } else {
        egui::Color32::WHITE
    };
    v.faint_bg_color = if t.is_dark {
        egui::Color32::from_rgb(0x20, 0x20, 0x28)
    } else {
        egui::Color32::from_rgb(0xF2, 0xF2, 0xF6)
    };

    v.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 6.0),
        blur: 20.0,
        spread: 0.0,
        color: egui::Color32::from_black_alpha(70),
    };
    v.popup_shadow = v.window_shadow;

    let r6 = egui::Rounding::same(6.0);
    v.widgets.noninteractive.rounding = r6;
    v.widgets.inactive.rounding = r6;
    v.widgets.hovered.rounding = r6;
    v.widgets.active.rounding = r6;
    v.widgets.open.rounding = r6;
    v.window_rounding = egui::Rounding::same(10.0);

    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    use egui::{FontFamily::Proportional, FontId, TextStyle};
    style.text_styles = [
        (TextStyle::Small, FontId::new(11.5, Proportional)),
        (TextStyle::Body, FontId::new(13.5, Proportional)),
        (TextStyle::Button, FontId::new(13.5, Proportional)),
        (TextStyle::Heading, FontId::new(18.0, Proportional)),
        (
            TextStyle::Monospace,
            FontId::new(14.0, egui::FontFamily::Monospace),
        ),
    ]
    .into();

    style.spacing.item_spacing = egui::vec2(7.0, 5.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.menu_margin = egui::Margin::same(6.0);
    style.spacing.indent = 16.0;
    style.spacing.interact_size.y = 24.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = true;
    style.spacing.tooltip_width = 280.0;

    ctx.set_style(style);
}
