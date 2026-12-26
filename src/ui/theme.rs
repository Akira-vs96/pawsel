use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

pub const BG_CANVAS: Color32 = Color32::from_rgb(0x12, 0x16, 0x1f);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x16, 0x1b, 0x26);
pub const BG_PANEL: Color32 = Color32::from_rgb(0x1b, 0x22, 0x30);
pub const BG_CARD: Color32 = Color32::from_rgb(0x21, 0x29, 0x3a);
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(0x28, 0x32, 0x46);
pub const BORDER: Color32 = Color32::from_rgb(0x26, 0x30, 0x42);

pub const ACCENT_GREEN: Color32 = Color32::from_rgb(0x22, 0xc5, 0x5e);
pub const ACCENT_GREEN_DIM: Color32 = Color32::from_rgb(0x16, 0x3c, 0x29);
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(0x38, 0xbd, 0xf8);
pub const ACCENT_PINK: Color32 = Color32::from_rgb(0xf4, 0x72, 0xb6);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
pub const ACCENT_RED: Color32 = Color32::from_rgb(0xef, 0x44, 0x44);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xf1, 0xf5, 0xf9);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x94, 0xa3, 0xb8);

pub fn apply_dark_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.window_fill = BG_CANVAS;
    visuals.panel_fill = BG_CANVAS;
    visuals.faint_bg_color = BG_PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(0x0d, 0x11, 0x18);
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);
    visuals.widgets.inactive.bg_fill = BG_CARD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_CYAN);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.bg_fill = ACCENT_GREEN_DIM;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT_GREEN);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.selection.bg_fill = ACCENT_GREEN_DIM;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_GREEN);
    ctx.set_visuals(visuals);
}
