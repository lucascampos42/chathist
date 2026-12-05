use std::sync::atomic::{AtomicBool, Ordering};

use egui::style::ScrollStyle;
use egui::{
    Color32, Context, FontData, FontFamily, FontId, FontInsert, FontPriority, InsertFontFamily,
    Stroke, TextStyle, Visuals,
};

use crate::model::Source;

pub const BG: Color32 = Color32::from_rgb(0x0f, 0x11, 0x15);
pub const PANEL: Color32 = Color32::from_rgb(0x0b, 0x0d, 0x10);
pub const RAISED: Color32 = Color32::from_rgb(0x17, 0x1a, 0x21);
pub const HOVER: Color32 = Color32::from_rgb(0x1e, 0x22, 0x2b);
pub const HAIRLINE: Color32 = Color32::from_rgb(0x22, 0x27, 0x30);
pub const TEXT: Color32 = Color32::from_rgb(0xec, 0xee, 0xf2);
pub const DIM: Color32 = Color32::from_rgb(0x9c, 0xa3, 0xaf);
pub const FAINT: Color32 = Color32::from_rgb(0x6b, 0x72, 0x80);
pub const ACCENT: Color32 = Color32::from_rgb(0x8b, 0x8f, 0xfb);
pub const ACCENT_SOFT: Color32 = Color32::from_rgba_premultiplied(0x19, 0x1a, 0x2d, 0x2e);
pub const DANGER: Color32 = Color32::from_rgb(0xf0, 0x71, 0x6a);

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

/// Usa as fontes do próprio sistema (Linux, macOS ou Windows) quando existem;
/// sem elas, o app cai nas fontes embutidas do egui e continua abrindo.
pub fn apply(ctx: &Context) {
    let has_display = insert_font(
        ctx,
        "display",
        &[
            "/usr/share/fonts/TTF/Inter-SemiBold.ttf",
            "/usr/share/fonts/inter/Inter-SemiBold.ttf",
            "/usr/share/fonts/TTF/OpenSans-SemiBold.ttf",
            "/usr/share/fonts/noto/NotoSans-SemiBold.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf",
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            "C:/Windows/Fonts/seguisb.ttf",
        ],
        FontFamily::Name("display".into()),
    );
    HAS_DISPLAY.store(has_display, Ordering::Relaxed);

    insert_font(
        ctx,
        "ui-sans",
        &[
            "/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf",
            "/usr/share/fonts/TTF/Inter-Regular.ttf",
            "/usr/share/fonts/inter/Inter-Regular.ttf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
            "C:/Windows/Fonts/segoeui.ttf",
        ],
        FontFamily::Proportional,
    );
    insert_font(
        ctx,
        "ui-mono",
        &[
            "/usr/share/fonts/Adwaita/AdwaitaMono-Regular.ttf",
            "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
            "/System/Library/Fonts/SFNSMono.ttf",
            "/System/Library/Fonts/Menlo.ttc",
            "C:/Windows/Fonts/CascadiaMono.ttf",
            "C:/Windows/Fonts/consola.ttf",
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
        visuals.window_corner_radius = 14.into();
        visuals.window_shadow = egui::Shadow {
            offset: [0, 10],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(110),
        };
        visuals.popup_shadow = egui::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(90),
        };
        visuals.menu_corner_radius = 10.into();
        visuals.extreme_bg_color = PANEL;
        visuals.faint_bg_color = RAISED;
        visuals.hyperlink_color = ACCENT;
        visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x8b, 0x8f, 0xfb, 60);
        visuals.selection.stroke = Stroke::new(1.0, ACCENT);

        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = PANEL;
        widgets.noninteractive.weak_bg_fill = PANEL;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, HAIRLINE);
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, DIM);
        widgets.noninteractive.corner_radius = 9.into();

        widgets.inactive.bg_fill = RAISED;
        widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        widgets.inactive.bg_stroke = Stroke::NONE;
        widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.inactive.corner_radius = 9.into();

        for widget in [&mut widgets.hovered, &mut widgets.active] {
            widget.bg_fill = HOVER;
            widget.weak_bg_fill = HOVER;
            widget.bg_stroke = Stroke::new(1.0, HAIRLINE);
            widget.fg_stroke = Stroke::new(1.0, TEXT);
            widget.corner_radius = 9.into();
        }

        widgets.open.bg_fill = HOVER;
        widgets.open.weak_bg_fill = HOVER;
        widgets.open.bg_stroke = Stroke::new(1.0, HAIRLINE);
        widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.open.corner_radius = 9.into();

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
