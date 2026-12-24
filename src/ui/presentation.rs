use crate::core::models::PresentationTheme;
use crate::render::paint_theme_bg;
use crate::services::monitor::MonitorInfo;
use eframe::egui::{self, Color32};

pub const PRESENTATION_VIEWPORT_ID: &str = "presentation_overlay_viewport";

pub fn viewport_id(monitor_name: &str) -> egui::ViewportId {
    egui::ViewportId::from_hash_of((PRESENTATION_VIEWPORT_ID, monitor_name))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentationAction {
    ToggleHide,
    NextSlide,
    PrevSlide,
    FirstSlide,
    LastSlide,
    Search,
}

pub struct PresentationView;

pub struct PresentationContent<'a> {
    pub text: &'a str,
    pub hidden: bool,
    pub theme: &'a PresentationTheme,
    pub design: Option<&'a crate::core::design::DesignDocument>,
    pub overlay: Option<&'a crate::core::design::DesignDocument>,
    pub themes: &'a [PresentationTheme],
    pub aspect: f32,
    pub active: bool,
    pub opacity: f32,
    pub wallpaper_design: Option<&'a crate::core::design::DesignDocument>,
    pub title: &'a str,
    pub artist: &'a str,
    pub slide_index: usize,
    pub is_song: bool,
    /// Logo oben rechts (Pfad), wenn eingeblendet.
    pub logo: Option<&'a str>,
    /// Aradhanai-Stageview: Uhrzeit oben links und Vorschau unten rechts.
    pub stage_info: Option<StageInfo>,
}

#[derive(Clone, Debug, Default)]
pub struct StageInfo {
    /// Ränder (Anteil) [oben, rechts, unten, links] – Uhr und Zeile bleiben im freien Bereich.
    pub margins: [f32; 4],
    pub clock: String,
    pub next_line: Option<String>,
}

impl PresentationView {
    pub fn show(
        ctx: &egui::Context,
        content: PresentationContent<'_>,
        target_monitor: Option<&MonitorInfo>,
        settings: &crate::core::preferences::AppSettings,
        animate: bool,
        is_open: &mut bool,
        mut on_action: impl FnMut(PresentationAction) -> bool,
    ) {
        let PresentationContent {
            text: content_text,
            hidden: is_hidden,
            theme,
            design,
            overlay,
            themes,
            aspect: aspect_ratio,
            active,
            opacity,
            wallpaper_design,
            title: _,
            artist: _,
            slide_index: _,
            is_song: _,
            logo,
            stage_info,
        } = content;
        let viewport_id = viewport_id(target_monitor.map(|m| m.name.as_str()).unwrap_or("default"));
        let monitor_bg = target_monitor
            .map(|m| settings.effective_wallpaper(&m.name))
            .unwrap_or_else(|| settings.effective_wallpaper(""));
        let transparent_wallpaper = matches!(
            monitor_bg,
            crate::core::preferences::PhysicalBackground::Transparent
        );
        let has_live_frame = active || opacity > 0.0;
        let overlay_window = crate::services::windowing::projection_window_mode()
            == crate::services::windowing::ProjectionWindowMode::Overlay;
        // The native-Wayland fallback cannot blend a fullscreen surface with
        // the desktop. True overlays can fade the entire frame directly.
        let stable_background = !overlay_window && transparent_wallpaper && has_live_frame;

        // Only the fallback changes fullscreen/visibility. Overlay windows keep
        // their native geometry, mapping and identity throughout the lifecycle.
        let transparent_standby = transparent_wallpaper && !has_live_frame;

        let builder = if let Some(target_mon) = target_monitor {
            let rect = target_mon.viewport_rect(ctx.zoom_factor());

            let builder = egui::ViewportBuilder::default()
                .with_title(settings.language.text("output-title"))
                .with_decorations(false)
                .with_transparent(true)
                .with_has_shadow(false)
                .with_fullscreen(!overlay_window && !transparent_standby)
                .with_resizable(false)
                .with_position(rect.min)
                .with_inner_size(rect.size());
            if overlay_window || transparent_standby {
                builder
            } else {
                builder.with_monitor(target_mon.winit_index)
            }
        } else {
            egui::ViewportBuilder::default()
                .with_title(settings.language.text("output-title"))
                .with_decorations(false)
                .with_transparent(true)
                .with_has_shadow(false)
                .with_fullscreen(!overlay_window && !transparent_standby)
        };

        let is_same_monitor_as_root = target_monitor.is_some_and(|target_mon| {
            if let Some(root_rect) = ctx.input(|i| i.viewport().inner_rect) {
                target_mon.viewport_rect(ctx.zoom_factor()).contains(root_rect.center())
            } else {
                false
            }
        });

        let window_level = if is_same_monitor_as_root {
            egui::WindowLevel::Normal
        } else {
            egui::WindowLevel::AlwaysOnTop
        };

        #[allow(unused_mut)]
        let mut builder = builder
            .with_active(false)
            .with_visible(overlay_window || !transparent_standby)
            .with_mouse_passthrough(!active)
            .with_window_level(window_level);
        #[cfg(target_os = "linux")]
        if overlay_window {
            // An unmanaged overlay has no maximize/map animation and the WM
            // cannot relocate or constrain it to another monitor's work area.
            builder = builder
                .with_override_redirect(true)
                .with_window_type(egui::X11WindowType::Notification);
        }
        ctx.show_viewport_immediate(viewport_id, builder, |ui, _class| {
            let standby_id = egui::Id::unique("physical_standby").with(viewport_id);
            let was_standby = ui.data_mut(|data| {
                let previous = data.get_temp::<bool>(standby_id).unwrap_or(true);
                data.insert_temp(standby_id, transparent_standby);
                previous
            });
            if !overlay_window && was_standby && !transparent_standby
                && let Some(monitor) = target_monitor {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::SetMonitor(monitor.winit_index));
                }
            // Guarantee full transparency base on the presentation viewport
            ui.visuals_mut().panel_fill = Color32::TRANSPARENT;
            ui.visuals_mut().window_fill = Color32::TRANSPARENT;
            ui.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;

            use crate::core::commands::Command;
            let shortcuts = &settings.shortcuts;
            if shortcuts.pressed(ui.ctx(), Command::Search) {
                on_action(PresentationAction::Search);
            }
            if settings.operator().keyboard_shortcuts
                && (shortcuts.pressed(ui.ctx(), Command::StopPresentation)
                    || shortcuts.pressed(ui.ctx(), Command::TogglePresentation))
            {
                *is_open = false;
            }
            if settings.operator().keyboard_shortcuts
                && shortcuts.pressed(ui.ctx(), Command::ToggleHide)
            {
                on_action(PresentationAction::ToggleHide);
            }
            if settings.operator().keyboard_shortcuts
                && shortcuts.pressed(ui.ctx(), Command::NextSlide)
            {
                if !on_action(PresentationAction::NextSlide) {
                    *is_open = false;
                }
            }
            if settings.operator().keyboard_shortcuts
                && shortcuts.pressed(ui.ctx(), Command::PreviousSlide)
            {
                on_action(PresentationAction::PrevSlide);
            }
            if settings.operator().keyboard_shortcuts
                && shortcuts.pressed(ui.ctx(), Command::FirstSlide)
            {
                on_action(PresentationAction::FirstSlide);
            }
            if settings.operator().keyboard_shortcuts
                && shortcuts.pressed(ui.ctx(), Command::LastSlide)
            {
                on_action(PresentationAction::LastSlide);
            }

            // Window close request from OS
            if ui.input(|i| i.viewport().close_requested()) {
                *is_open = false;
                if settings.persistent_physical_output {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }

            // Panel with theme background and styled lyrics
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let full_rect = ui.max_rect();
                    if opacity < 1.0 || settings.use_wallpaper_in_presentation {
                        paint_wallpaper(
                            ui.painter(),
                            full_rect,
                            monitor_bg,
                            wallpaper_design,
                            themes,
                        );
                    }
                    let width = full_rect.width().min(full_rect.height() * aspect_ratio);
                    let output_rect = egui::Rect::from_center_size(
                        full_rect.center(),
                        egui::vec2(width, width / aspect_ratio),
                    );

                    // Wallpaper belongs to standby or persistent presentation background if enabled.
                    let mut presentation = ui.painter().clone();
                    presentation.multiply_opacity(opacity);
                    let background = if stable_background {
                        ui.painter()
                    } else {
                        &presentation
                    };
                    if has_live_frame && design.is_none() && !settings.use_wallpaper_in_presentation {
                        paint_theme_bg(background, output_rect, theme, 0.0);
                    } else if stable_background
                        && let Some(design) = design
                        && !is_festive_design(design) {
                            paint_design_background(background, output_rect, design, themes);
                        }
                    let content_rect = if stable_background && animate {
                        output_rect.translate(egui::vec2(
                            0.0,
                            (1.0 - opacity) * 8.0 * output_rect.height() / 720.0,
                        ))
                    } else {
                        output_rect
                    };
                    if opacity > 0.0 && !is_hidden {
                        if let Some(design) = design {
                            if stable_background && !is_festive_design(design) {
                                let mut foreground = design.clone();
                                foreground.background_mode = "transparent".into();
                                crate::render::design::paint_with_transition(
                                    &presentation,
                                    content_rect,
                                    &foreground,
                                    egui::Id::NULL.with("physical_design_transition").with(viewport_id),
                                    animate,
                                );
                            } else {
                                crate::render::design::paint_themed_with_transition(
                                    &presentation,
                                    content_rect,
                                    design,
                                    themes,
                                    egui::Id::NULL.with("physical_design_transition").with(viewport_id),
                                    animate,
                                );
                            }
                        } else {
                            crate::services::effects::render(
                                &presentation,
                                content_rect,
                                theme,
                                content_text,
                                egui::Id::NULL.with("physical_slide_transition").with(viewport_id),
                                animate,
                            );
                        }
                        if let Some(overlay) = overlay {
                            crate::render::design::paint_with_transition(
                                &presentation,
                                content_rect,
                                overlay,
                                egui::Id::NULL.with("physical_overlay_transition").with(viewport_id),
                                animate,
                            );
                        }
                    }
                    // Logo bleibt auch bei ausgeblendetem Text sichtbar.
                    if (active || opacity > 0.0)
                        && let Some(path) = logo {
                            let logo_rect = stage_info.as_ref().map_or(output_rect, |info| {
                                let [top, right, bottom, left] = info.margins;
                                egui::Rect::from_min_max(
                                    egui::pos2(
                                        output_rect.left() + output_rect.width() * left,
                                        output_rect.top() + output_rect.height() * top,
                                    ),
                                    egui::pos2(
                                        output_rect.right() - output_rect.width() * right,
                                        output_rect.bottom() - output_rect.height() * bottom,
                                    ),
                                )
                            });
                            paint_logo(ui.painter(), logo_rect, path);
                        }
                    if (active || opacity > 0.0)
                        && let Some(info) = &stage_info {
                            paint_stage_info(ui.painter(), output_rect, info);
                        }
                });
        });
    }
}


/// Thuthi: Silvester- und Gottesdienst-Countdown malen ihren Hintergrund selbst
/// (Nachthimmel/Feuerwerk bzw. Schwarz). Auf den Ausgängen sonst nur transparent →
/// das Windows-Hintergrundbild schien durch.
fn is_festive_design(design: &crate::core::design::DesignDocument) -> bool {
    use crate::render::design::festive;
    design.background_mode == festive::MODE || design.background_mode == festive::SERVICE_MODE
}

fn paint_design_background(
    painter: &egui::Painter,
    rect: egui::Rect,
    design: &crate::core::design::DesignDocument,
    themes: &[PresentationTheme],
) {
    match design.background_mode.as_str() {
        "color" => {
            let [r, g, b, a] = design.background;
            painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(r, g, b, a));
        }
        "theme" => {
            if let Some(theme) = themes
                .iter()
                .find(|theme| Some(&theme.id) == design.theme_id.as_ref())
                .or_else(|| themes.first())
            {
                paint_theme_bg(painter, rect, theme, 0.0);
            }
        }
        _ => {
            // "transparent" / no background: do not paint presentation theme
        }
    }
}

/// Logo oben rechts: 16 % der Bildhöhe, 3 % Abstand zum Rand.
/// Uhr oben links, nächste Zeile unten rechts – groß, fett und innerhalb der Ränder.
pub fn paint_stage_info(painter: &egui::Painter, rect: egui::Rect, info: &StageInfo) {
    let [top, right, bottom, left] = info.margins;
    let inner = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * left, rect.top() + rect.height() * top),
        egui::pos2(rect.right() - rect.width() * right, rect.bottom() - rect.height() * bottom),
    );
    let margin = inner.height() * 0.025;
    let bold = egui::FontFamily::Name("inter_bold".into());
    let size = (inner.height() * 0.075).max(18.0);

    // Uhr
    let clock = painter.layout_no_wrap(info.clock.clone(), egui::FontId::new(size, bold.clone()), Color32::WHITE);
    let clock_rect = egui::Align2::LEFT_TOP.anchor_size(inner.left_top() + egui::vec2(margin, margin), clock.size());
    painter.rect_filled(clock_rect.expand2(egui::vec2(size * 0.3, size * 0.12)), size * 0.2, Color32::from_black_alpha(190));
    painter.galley(clock_rect.min, clock, Color32::WHITE);

    // Nächste Zeile(n): zweizeilig, direkt im unteren Bereich der Fläche.
    if let Some(next) = info.next_line.as_deref().filter(|n| !n.trim().is_empty()) {
        let max_chars = 48;
        let lines: Vec<String> = next
            .lines()
            .take(2)
            .map(|line| {
                let mut t: String = line.chars().take(max_chars).collect();
                if line.chars().count() > max_chars {
                    t.push('…');
                }
                t
            })
            .collect();
        let color = Color32::from_rgb(253, 224, 71);
        let galley = painter.layout(
            format!("» {}", lines.join("\n   ")),
            egui::FontId::new(size * 0.62, bold),
            color,
            inner.width() * 0.8,
        );
        let anchor = egui::pos2(inner.right() - margin, inner.bottom() - margin);
        let text_rect = egui::Align2::RIGHT_BOTTOM.anchor_size(anchor, galley.size());
        painter.rect_filled(text_rect.expand2(egui::vec2(size * 0.3, size * 0.15)), size * 0.2, Color32::from_black_alpha(190));
        painter.galley(text_rect.min, galley, color);
    }
}

pub fn paint_logo(painter: &egui::Painter, rect: egui::Rect, path: &str) {
    let Some(tex) = crate::render::theme::get_or_load_texture(painter.ctx(), path) else {
        painter.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        return;
    };
    let [w, h] = tex.size();
    if w == 0 || h == 0 {
        return;
    }
    let height = rect.height() * 0.16;
    let width = height * w as f32 / h as f32;
    let margin = rect.height() * 0.03;
    let logo_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - margin - width, rect.top() + margin),
        egui::vec2(width, height),
    );
    painter.image(
        tex.id(),
        logo_rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

pub fn paint_wallpaper(
    painter: &egui::Painter,
    rect: egui::Rect,
    background: &crate::core::preferences::PhysicalBackground,
    design: Option<&crate::core::design::DesignDocument>,
    themes: &[PresentationTheme],
) {
    paint_wallpaper_with_radius(painter, rect, background, design, themes, 0.0, false);
}

pub fn paint_desktop_fallback_pattern(painter: &egui::Painter, rect: egui::Rect, corner_radius: f32) {
    painter.rect_filled(rect, corner_radius, Color32::from_rgb(18, 22, 32));
    let clipped = painter.with_clip_rect(rect);
    let step = 20.0f32;
    let dot_radius = 1.0f32;
    let dot_color = Color32::from_rgba_unmultiplied(255, 255, 255, 22);
    let x_count = (rect.width() / step).ceil() as i32;
    let y_count = (rect.height() / step).ceil() as i32;
    for y in 0..=y_count {
        for x in 0..=x_count {
            let p = egui::pos2(rect.min.x + x as f32 * step, rect.min.y + y as f32 * step);
            if rect.contains(p) {
                clipped.circle_filled(p, dot_radius, dot_color);
            }
        }
    }
}

pub fn paint_wallpaper_with_radius(
    painter: &egui::Painter,
    rect: egui::Rect,
    background: &crate::core::preferences::PhysicalBackground,
    design: Option<&crate::core::design::DesignDocument>,
    themes: &[PresentationTheme],
    corner_radius: f32,
    resolve_os_desktop: bool,
) {
    use crate::core::preferences::PhysicalBackground;
    match background {
        PhysicalBackground::Transparent => {
            if resolve_os_desktop {
                if let Some(os_bg) = crate::services::desktop_wallpaper::os_wallpaper() {
                    let theme = PresentationTheme {
                        id: "physical_wallpaper_os".into(),
                        bg_type: "image".into(),
                        bg_image_path: os_bg,
                        bg_top: Color32::BLACK,
                        bg_bottom: Color32::BLACK,
                        is_gradient: false,
                        ..Default::default()
                    };
                    paint_theme_bg(painter, rect, &theme, corner_radius);
                } else {
                    paint_desktop_fallback_pattern(painter, rect, corner_radius);
                }
            }
        }
        PhysicalBackground::Color { rgb } => {
            painter.rect_filled(rect, corner_radius, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
        }
        PhysicalBackground::Image { path } | PhysicalBackground::Video { path } => {
            let theme = PresentationTheme {
                id: "physical_wallpaper".into(),
                bg_type: if matches!(background, PhysicalBackground::Video { .. }) {
                    "video"
                } else {
                    "image"
                }
                .into(),
                bg_image_path: path.clone(),
                bg_top: Color32::BLACK,
                bg_bottom: Color32::BLACK,
                is_gradient: false,
                ..Default::default()
            };
            paint_theme_bg(painter, rect, &theme, corner_radius);
        }
        PhysicalBackground::Design { .. } => {
            if let Some(design) = design {
                crate::render::design::paint_themed(painter, rect, design, themes);
            }
        }
        PhysicalBackground::Theme { id } => {
            if let Some(theme) = themes.iter().find(|theme| theme.id == *id) {
                paint_theme_bg(painter, rect, theme, corner_radius);
            }
        }
    }
}
