//! Paleta y estilo oscuro de la interfaz.

use eframe::egui::{self, Color32, FontId, Stroke, TextStyle};

pub const BG: Color32 = Color32::from_rgb(0x0B, 0x0E, 0x14);
pub const CARD: Color32 = Color32::from_rgb(0x14, 0x19, 0x22);
pub const ROW: Color32 = Color32::from_rgb(0x11, 0x16, 0x1E);
pub const FIELD: Color32 = Color32::from_rgb(0x0E, 0x13, 0x1A);
pub const STROKE: Color32 = Color32::from_rgb(0x23, 0x2B, 0x38);
pub const TEXT: Color32 = Color32::from_rgb(0xE6, 0xED, 0xF3);
pub const MUTED: Color32 = Color32::from_rgb(0x8B, 0x98, 0xA9);
pub const ACCENT: Color32 = Color32::from_rgb(0x34, 0xD3, 0x99);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x10, 0x3B, 0x2E);
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x04, 0x1A, 0x12);

pub fn install(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();

    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = FIELD;
    visuals.faint_bg_color = CARD;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = ACCENT_DIM;
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);

    let widget = |fill: Color32, fg: Color32, stroke: Color32| egui::style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0_f32, stroke),
        rounding: egui::Rounding::same(8.0),
        fg_stroke: Stroke::new(1.0_f32, fg),
        expansion: 0.0,
    };

    visuals.widgets.noninteractive = widget(CARD, TEXT, STROKE);
    visuals.widgets.inactive = widget(
        Color32::from_rgb(0x1B, 0x22, 0x2D),
        TEXT,
        Color32::from_rgb(0x2A, 0x33, 0x42),
    );
    visuals.widgets.hovered = widget(
        Color32::from_rgb(0x22, 0x2B, 0x39),
        Color32::WHITE,
        Color32::from_rgb(0x3A, 0x46, 0x58),
    );
    visuals.widgets.active = widget(
        Color32::from_rgb(0x26, 0x31, 0x42),
        Color32::WHITE,
        ACCENT,
    );
    visuals.widgets.open = widget(
        Color32::from_rgb(0x1B, 0x22, 0x2D),
        TEXT,
        Color32::from_rgb(0x2A, 0x33, 0x42),
    );

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(11.0, 6.0);
    style.spacing.interact_size.y = 26.0;
    style.spacing.scroll.bar_width = 6.0;
    style.text_styles = [
        (TextStyle::Heading, FontId::proportional(20.0)),
        (TextStyle::Body, FontId::proportional(13.5)),
        (TextStyle::Button, FontId::proportional(13.0)),
        (TextStyle::Small, FontId::proportional(11.5)),
        (TextStyle::Monospace, FontId::monospace(12.0)),
    ]
    .into();

    ctx.set_style(style);
}
