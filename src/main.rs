#![recursion_limit = "256"]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod app;
pub mod core;
pub mod render;
pub mod services;
pub mod ui;

use app::PresentationApp;
use eframe::egui;

fn main() -> eframe::Result {
    #[cfg(target_os = "linux")]
    if std::env::args().nth(1).as_deref() == Some("--configure-mdns") {
        if let Err(error) = services::discovery::install::configure() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return Ok(());
    }

    #[cfg(target_os = "linux")]
    {
        services::audio::silence_audio_backend_noise();
    }

    let args: Vec<String> = std::env::args().skip(1).collect();
    let file_args: Vec<std::path::PathBuf> = args
        .into_iter()
        .filter(|a| !a.starts_with("--"))
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_file())
        .collect();

    if !file_args.is_empty() && services::ipc::send_paths_to_running_instance(&file_args) {
        return Ok(());
    }
    // Thuthi (portabel): immer im App-Ordner arbeiten – Datenbank, Hintergründe, Medien,
    // Schriften liegen dort gebündelt, relative Pfade funktionieren so überall.
    #[cfg(windows)]
    let file_args: Vec<std::path::PathBuf> = {
        let absolute: Vec<_> = file_args
            .into_iter()
            .map(|p| p.canonicalize().unwrap_or(p))
            .collect();
        let _ = std::env::set_current_dir(core::preferences::app_dir());
        absolute
    };

    let native_options = native_options();
    let app = match PresentationApp::open_workspace("omni-presenter.db") {
        Ok(app) => app,
        Err(error) => {
            let language = core::i18n::Language::system();
            let description = language.format(
                "services-workspace-open-failed",
                &[("error", &error.to_string())],
            );
            eprintln!("{description}");
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title(language.text("services-workspace-open-failed-title"))
                .set_description(description)
                .show();
            return Err(eframe::Error::AppCreation(error));
        }
    };

    eframe::run_native(
        "Presentation Control Panel",
        native_options,
        Box::new(move |cc| {
            if let Some(state) = &cc.wgpu_render_state {
                services::shaders::install(state, &cc.egui_ctx);
                render::design::install(state, &cc.egui_ctx);
            }
            setup_fonts_and_style(&cc.egui_ctx);
            let mut app = app;
            app.enable_ipc(file_args, &cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

fn native_options() -> eframe::NativeOptions {
    let mut builder = egui::ViewportBuilder::default()
        // eframe uses the ROOT viewport flag to enable alpha-capable
        // backbuffers for every wgpu viewport, including the projector.
        .with_transparent(true)
        .with_inner_size([1260.0, 760.0])
        .with_min_inner_size([980.0, 600.0])
        // Thuthi Presenter: immer maximiert starten.
        .with_maximized(true)
        .with_title("Thuthi Presenter · துதி");

    if let Some(icon) = services::windowing::app_icon() {
        builder = builder.with_icon(icon);
    }

    let mut options = eframe::NativeOptions {
        viewport: builder,
        ..Default::default()
    };
    services::windowing::configure(&mut options);
    options
}

fn setup_fonts_and_style(ctx: &egui::Context) {
    ctx.set_fonts(render::fonts::definitions());

    // Setup clean modern light visuals matching target design
    let mut visuals = egui::Visuals::light();
    visuals.window_fill = egui::Color32::WHITE;
    visuals.panel_fill = egui::Color32::WHITE;
    visuals.extreme_bg_color = egui::Color32::from_rgb(248, 249, 250);
    visuals.override_text_color = Some(egui::Color32::from_rgb(20, 24, 33));
    visuals.widgets.noninteractive.bg_fill = egui::Color32::WHITE;
    visuals.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(226, 232, 240));
    visuals.widgets.noninteractive.fg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(20, 24, 33));
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(245, 246, 249);
    visuals.widgets.inactive.fg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(75, 85, 99));
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(238, 241, 246);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(17, 24, 39));
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(229, 233, 240);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(17, 24, 39));
    visuals.selection.bg_fill = egui::Color32::from_rgb(224, 231, 255);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style_of(egui::Theme::Light)).clone();
    style.interaction.selectable_labels = false;
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    ctx.set_style_of(egui::Theme::Light, style.clone());
    ctx.set_style_of(egui::Theme::Dark, style);
}
