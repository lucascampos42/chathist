use std::sync::atomic::{AtomicBool, Ordering};

use egui::style::ScrollStyle;
use egui::{
    Color32, Context, FontData, FontFamily, FontId, FontInsert, FontPriority, InsertFontFamily,
    Stroke, TextStyle, Visuals,
};

use crate::model::Source;

pub const BG: Color32 = Color32::from_rgb(0x10, 0x12, 0x16);
pub const PANEL: Color32 = Color32::from_rgb(0x0c, 0x0e, 0x12);
pub const RAISED: Color32 = Color32::from_rgb(0x17, 0x1b, 0x22);
pub const HOVER: Color32 = Color32::from_rgb(0x1d, 0x22, 0x2a);
pub const HAIRLINE: Color32 = Color32::from_rgb(0x23, 0x28, 0x31);
pub const TEXT: Color32 = Color32::from_rgb(0xe7, 0xe4, 0xdc);
pub const DIM: Color32 = Color32::from_rgb(0x9a, 0xa0, 0xaa);
pub const FAINT: Color32 = Color32::from_rgb(0x6b, 0x72, 0x80);
pub const ACCENT: Color32 = Color32::from_rgb(0xd7, 0xa5, 0x5f);
pub const DANGER: Color32 = Color32::from_rgb(0xc9, 0x6f, 0x62);

static HAS_DISPLAY: AtomicBool = AtomicBool::new(false);

pub fn ui(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn display(size: f32) -> FontId {
    let family = if HAS_DISPLAY.load(Ordering::Relaxed) {
        FontFamily::Name("display".into())
    } else {
        FontFamily::Proportional
    };
    FontId::new(size, family)
}

pub fn source_color(source: Source) -> Color32 {
    match source {
        Source::OpenCode => Color32::from_rgb(0x7f, 0xb6, 0x9b),
        Source::Claude => Color32::from_rgb(0xd0, 0x8b, 0x6a),
        Source::Codex => Color32::from_rgb(0x74, 0xb3, 0xb8),
        Source::Antigravity => Color32::from_rgb(0xa5, 0x94, 0xd6),
        Source::AntigravityIde => Color32::from_rgb(0x89, 0xa9, 0xcc),
        Source::Goose => Color32::from_rgb(0xd8, 0xc0, 0x84),
    }
}

pub fn role_color(role: crate::model::Role) -> Color32 {
    match role {
        crate::model::Role::User => ACCENT,
        crate::model::Role::Assistant => DIM,
        crate::model::Role::System => FAINT,
        crate::model::Role::Tool => FAINT,
        crate::model::Role::Other => DIM,
    }
}

/// Uses the desktop's own families when present, so the app blends into GNOME
/// on Linux and still starts on machines without these files.
pub fn apply(ctx: &Context) {
    let serif = insert_font(
        ctx,
        "display",
        &["/usr/share/fonts/TTF/DejaVuSerifCondensed.ttf"],
        FontFamily::Name("display".into()),
    );
    HAS_DISPLAY.store(serif, Ordering::Relaxed);

    insert_font(
        ctx,
        "ui-sans",
        &["/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf"],
        FontFamily::Proportional,
    );
    insert_font(
        ctx,
        "ui-mono",
        &[
            "/usr/share/fonts/Adwaita/AdwaitaMono-Regular.ttf",
            "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf",
        ],
        FontFamily::Monospace,
    );
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, display(24.0)),
            (TextStyle::Body, ui(15.0)),
            (TextStyle::Button, ui(13.5)),
            (TextStyle::Small, ui(12.0)),
            (TextStyle::Monospace, mono(12.5)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(11.0, 6.0);
        style.spacing.interact_size.y = 26.0;
        style.spacing.scroll = ScrollStyle::thin();
        style.animation_time = 0.12;

        let mut visuals = Visuals::dark();
        visuals.override_text_color = Some(TEXT);
        visuals.panel_fill = BG;
        visuals.window_fill = RAISED;
        visuals.window_stroke = Stroke::new(1.0, HAIRLINE);
        visuals.window_corner_radius = 12.into();
        visuals.menu_corner_radius = 10.into();
        visuals.extreme_bg_color = PANEL;
        visuals.faint_bg_color = RAISED;
        visuals.hyperlink_color = ACCENT;
        visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0xd7, 0xa5, 0x5f, 56);
        visuals.selection.stroke = Stroke::new(1.0, ACCENT);

        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = PANEL;
        widgets.noninteractive.weak_bg_fill = PANEL;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, HAIRLINE);
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, DIM);
        widgets.noninteractive.corner_radius = 8.into();

        widgets.inactive.bg_fill = RAISED;
        widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        widgets.inactive.bg_stroke = Stroke::NONE;
        widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.inactive.corner_radius = 8.into();

        for widget in [&mut widgets.hovered, &mut widgets.active] {
            widget.bg_fill = HOVER;
            widget.weak_bg_fill = HOVER;
            widget.bg_stroke = Stroke::new(1.0, HAIRLINE);
            widget.fg_stroke = Stroke::new(1.0, TEXT);
            widget.corner_radius = 8.into();
        }

        widgets.open.bg_fill = HOVER;
        widgets.open.weak_bg_fill = HOVER;
        widgets.open.bg_stroke = Stroke::new(1.0, HAIRLINE);
        widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.open.corner_radius = 8.into();

        style.visuals = visuals;
    });
}

fn insert_font(ctx: &Context, name: &str, candidates: &[&str], family: FontFamily) -> bool {
    for path in candidates {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        ctx.add_font(FontInsert {
            name: name.to_string(),
            data: FontData::from_owned(bytes),
            families: vec![InsertFontFamily {
                family,
                priority: FontPriority::Highest,
            }],
        });
        return true;
    }
    false
}
