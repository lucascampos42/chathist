mod app;
mod cli;
mod essentials;
mod export;
mod filters;
mod model;
mod search;
mod settings;
mod sources;
mod theme;
mod ui;
mod update;

use eframe::egui;

use app::App;

fn main() -> eframe::Result {
    if cli::handle_cli() {
        return Ok(());
    }

    let settings = settings::Settings::load();
    let theme = app::theme_preference(&settings.theme);
    let size = settings.window.unwrap_or([1280.0, 820.0]);

    // Mesmo nome do arquivo .desktop, para o Wayland achar o ícone.
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size([900.0, 520.0])
        .with_title("chathist")
        .with_app_id("chathist");
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!(
        "../assets/icons/hicolor/256x256/apps/chathist.png"
    )) {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "chathist",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            cc.egui_ctx.set_theme(theme);
            theme::apply_palette(&cc.egui_ctx, theme::resolve(&cc.egui_ctx, theme));
            Ok(Box::new(App::new(cc, settings)))
        }),
    )
}
