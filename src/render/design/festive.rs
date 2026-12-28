//! Thuthi: festlicher Silvester-Hintergrund – Nachthimmel, goldene Lichtpunkte und
//! Feuerwerk. Vor Mitternacht dezent, ab 00:00 ein großes Feuerwerk.
//! Alles wird pro Frame aus der Uhrzeit berechnet (kein Zustand, keine Videodatei).
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2};

/// Hintergrundmodus, der diesen Effekt auslöst.
pub const MODE: &str = "silvester";
/// Thuthi: Gottesdienst-Countdown – dunkler Hintergrund, nach Beginn nur noch schwarz.
pub const SERVICE_MODE: &str = "gottesdienst";

/// Gottesdienst-Countdown: ruhiger dunkler Verlauf mit sanftem Türkis-Leuchten.
pub fn paint_service(painter: &egui::Painter, rect: Rect, started: bool) {
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(rect));
    if started {
        painter.rect_filled(rect, 0.0, Color32::BLACK);
        return;
    }
    gradient(&painter, rect, Color32::from_rgb(6, 20, 24), Color32::from_rgb(1, 3, 5));
    glow(
        &painter,
        Pos2::new(rect.center().x, rect.bottom() + rect.height() * 0.2),
        rect.width() * 0.55,
        Color32::from_rgba_unmultiplied(20, 184, 166, 90),
    );
}

/// Ist der Gottesdienst-Countdown abgelaufen?
pub fn service_started(scene: &crate::core::design::DesignDocument, now_ms: u64) -> bool {
    scene.layers.iter().any(|layer| match &layer.content {
        crate::core::design::LayerContent::Countdown(c) => c.daily_service && c.remaining(now_ms) == 0,
        _ => false,
    })
}

fn hash(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

/// Zufallszahl 0..1 aus Startwert und Kanal.
fn rnd(seed: u64, channel: u64) -> f32 {
    (hash(seed.wrapping_mul(31).wrapping_add(channel)) % 10_000) as f32 / 10_000.0
}

const PALETTE: [[u8; 3]; 8] = [
    [255, 214, 102], // gold
    [255, 190, 70],  // warmes Gold
    [255, 150, 60],  // orange
    [255, 244, 214], // weißgold
    [255, 214, 102], // gold (häufiger)
    [255, 110, 110], // rot
    [140, 230, 160], // grün
    [255, 150, 220], // rosa
];

fn color(seed: u64, alpha: f32) -> Color32 {
    // Meist Gold-/Orangetöne wie im Beispielvideo, selten bunt.
    let index = if rnd(seed, 90) < 0.8 { (rnd(seed, 91) * 5.0) as usize } else { 5 + (rnd(seed, 92) * 3.0) as usize };
    let [r, g, b] = PALETTE[index.min(PALETTE.len() - 1)];
    Color32::from_rgba_unmultiplied(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Nur Gold-/Weißtöne für die ruhigen Lichtpunkte.
fn gold(seed: u64, alpha: f32) -> Color32 {
    let [r, g, b] = PALETTE[[0, 1, 3, 4][(rnd(seed, 93) * 4.0) as usize % 4]];
    Color32::from_rgba_unmultiplied(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

fn gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// Weicher, elliptischer Verlauf von `inner` (Mitte) nach `outer` (Rand).
fn radial(painter: &egui::Painter, center: Pos2, rx: f32, ry: f32, inner: Color32, outer: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, inner);
    let n = 64;
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(Pos2::new(center.x + rx * a.cos(), center.y + ry * a.sin()), outer);
        if i > 0 {
            mesh.add_triangle(0, i as u32, i as u32 + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Text mit weichem, dunklem Schatten (gut lesbar vor Feuerwerk).
fn shadowed(painter: &egui::Painter, pos: Pos2, text: &str, font: egui::FontId, color: Color32) {
    let r = font.size * 0.035 + 1.5;
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7, 0.7), (-0.7, 0.7), (0.7, -0.7), (-0.7, -0.7)] {
        for k in [1.0, 2.0] {
            painter.text(pos + Vec2::new(dx * r * k, dy * r * k), egui::Align2::CENTER_CENTER, text, font.clone(), Color32::from_black_alpha(55));
        }
    }
    painter.text(pos, egui::Align2::CENTER_CENTER, text, font, color);
}

fn glow(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    // weicher Lichtkreis aus mehreren transparenten Ringen
    for step in 0..6 {
        let f = 1.0 - step as f32 / 6.0;
        let a = (color.a() as f32 * 0.18 * (1.0 - f) + 1.0) as u8;
        painter.circle_filled(
            center,
            radius * f,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a),
        );
    }
}

/// Zeichnet den Hintergrund. `now_ms` = aktuelle Zeit, `target_ms` = Mitternacht.
pub fn paint(painter: &egui::Painter, rect: Rect, now_ms: u64, target_ms: Option<u64>) {
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(rect));
    let scale = (rect.height() / 720.0).max(0.05);
    let t = (now_ms % 86_400_000) as f64 / 1000.0;
    let celebrating = target_ms.is_some_and(|target| now_ms >= target);
    let since = target_ms
        .filter(|_| celebrating)
        .map(|target| (now_ms - target) as f64 / 1000.0)
        .unwrap_or(0.0);

    // Nachthimmel
    gradient(&painter, rect, Color32::from_rgb(10, 12, 34), Color32::from_rgb(2, 2, 8));
    // warmes Leuchten vom Horizont, nach Mitternacht kräftiger
    let horizon = Pos2::new(rect.center().x, rect.bottom() + rect.height() * 0.15);
    glow(
        &painter,
        horizon,
        rect.width() * 0.6,
        Color32::from_rgba_unmultiplied(255, 170, 60, if celebrating { 200 } else { 110 }),
    );

    // goldene Lichtpunkte (Bokeh), steigen langsam auf und funkeln
    let bokeh = if celebrating { 90 } else { 60 };
    for i in 0..bokeh {
        let seed = 10_000 + i as u64;
        let speed = 0.006 + rnd(seed, 1) as f64 * 0.02;
        let y = (rnd(seed, 2) as f64 - t * speed).rem_euclid(1.1) as f32 - 0.05;
        let x = rnd(seed, 3) + ((t * 0.3 + rnd(seed, 4) as f64 * 6.0).sin() as f32) * 0.01;
        let twinkle = 0.5 + 0.5 * ((t * (1.0 + rnd(seed, 5) as f64 * 2.0) + i as f64).sin() as f32);
        let radius = (1.5 + rnd(seed, 6) * 6.0) * scale;
        let alpha = (0.15 + 0.45 * twinkle) * if radius > 5.0 * scale { 0.5 } else { 1.0 };
        painter.circle_filled(
            Pos2::new(rect.left() + x * rect.width(), rect.top() + y * rect.height()),
            radius,
            gold(seed, alpha),
        );
    }

    // Feuerwerk: vor Mitternacht vereinzelt, ab 00:00 Finale, danach weiter festlich
    let interval = if !celebrating {
        2.8
    } else if since < 90.0 {
        0.22
    } else if since < 600.0 {
        0.4
    } else {
        0.8
    };
    let rocket = 0.9_f64; // Aufstieg
    let burst = 1.8_f64; // Explosion
    let life = rocket + burst;
    let first = ((t - life) / interval).floor() as i64;
    let last = (t / interval).floor() as i64;
    for k in first..=last {
        let start = k as f64 * interval;
        let age = t - start;
        if !(0.0..life).contains(&age) {
            continue;
        }
        let seed = hash(k as u64 ^ (interval.to_bits()));
        let size = if celebrating { 0.8 + rnd(seed, 1) * 0.7 } else { 0.5 + rnd(seed, 1) * 0.4 };
        let target = Pos2::new(
            rect.left() + rect.width() * (0.1 + rnd(seed, 2) * 0.8),
            rect.top() + rect.height() * (0.12 + rnd(seed, 3) * 0.4),
        );
        let base = Pos2::new(target.x + (rnd(seed, 4) - 0.5) * rect.width() * 0.08, rect.bottom());
        if age < rocket {
            // Rakete mit Funkenschweif
            let p = (age / rocket) as f32;
            let eased = 1.0 - (1.0 - p) * (1.0 - p);
            let head = base + (target - base) * eased;
            let tail = base + (target - base) * (eased - 0.12).max(0.0);
            painter.line_segment([tail, head], Stroke::new(2.0 * scale, color(seed, 0.45)));
            painter.circle_filled(head, 2.5 * scale, Color32::from_rgb(255, 240, 200));
            continue;
        }
        let tau = (age - rocket) as f32;
        let fade = (1.0 - tau / burst as f32).max(0.0).powf(2.0);
        if fade < 0.03 {
            continue;
        }
        // Lichtblitz am Anfang
        if tau < 0.25 {
            glow(&painter, target, 90.0 * scale * size, color(seed, (1.0 - tau / 0.25) * 0.9));
        }
        let sparks = if celebrating { 72 } else { 48 };
        let reach = 230.0 * scale * size;
        let gravity = 40.0 * scale;
        let progress = 1.0 - (-3.2 * tau).exp();
        let spark_color = color(seed, fade);
        let two_tone = rnd(seed, 7) < 0.35;
        for s in 0..sparks {
            let angle = s as f32 / sparks as f32 * std::f32::consts::TAU + rnd(seed, 100 + s) * 0.15;
            let speed = 0.75 + rnd(seed, 200 + s) * 0.35;
            let dir = Vec2::angled(angle) * speed * reach;
            let pos = target + dir * progress + Vec2::new(0.0, gravity * tau * tau);
            let prev_progress = 1.0 - (-3.2 * (tau - 0.09).max(0.0)).exp();
            let prev = target + dir * prev_progress + Vec2::new(0.0, gravity * (tau - 0.09).max(0.0).powi(2));
            let c = if two_tone && s % 2 == 1 { color(seed ^ 0xabc, fade) } else { spark_color };
            painter.line_segment([prev, pos], Stroke::new(1.6 * scale * size, c));
            // funkelnde Spitzen gegen Ende
            let flicker = 0.5 + 0.5 * ((t * 25.0 + s as f64).sin() as f32);
            painter.circle_filled(pos, (0.8 + 1.4 * flicker * fade) * scale * size, c);
        }
    }

    painter.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

/// Thuthi: Alles zeichnet `paint_classic`; die Ebenen (nur der Countdown) bleiben unsichtbar.
pub fn foreground(
    scene: &crate::core::design::DesignDocument,
    _now_ms: u64,
) -> crate::core::design::DesignDocument {
    let mut fg = scene.clone();
    fg.background_mode = "transparent".into();
    fg.layers.clear();
    fg
}

/// Echtes Feuerwerk-Video (Medien, Name mit „Feuerwerk“/„Firework“) – aus frame.rs gesetzt.
pub static FIREWORK_VIDEO: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// Eigener Hintergrund (Medien, Name mit „Silvester“; Video oder Bild) – aus frame.rs gesetzt.
pub static SILVESTER_BACKGROUND: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

const CHAMPAGNE: Color32 = Color32::from_rgb(217, 189, 134);
const CHAMPAGNE_SOFT: Color32 = Color32::from_rgb(191, 164, 116);
const IVORY: Color32 = Color32::from_rgb(239, 230, 210);
const SERIF: &str = "Cormorant Garamond Light";
const CAPS: &str = "Cinzel";
const THIN: &str = "Jost";

fn media_background(painter: &egui::Painter, rect: Rect, path: &str, dim: u8) {
    let mut theme = crate::core::models::PresentationTheme::default();
    let lower = path.to_lowercase();
    if [".png", ".jpg", ".jpeg", ".webp", ".bmp"].iter().any(|e| lower.ends_with(e)) {
        theme.bg_type = "image".into();
        theme.bg_image_path = path.to_string();
    } else {
        theme.bg_type = "video".into();
        theme.options.video.path = path.to_string();
        theme.options.video.repeat = true;
        theme.options.video.paused = false;
    }
    crate::render::paint_theme_bg(painter, rect, &theme, 0.0);
    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(dim));
}

fn font(painter: &egui::Painter, name: &str, size: f32) -> egui::FontId {
    crate::core::models::fonts::ensure_font_loaded_in_egui(painter.ctx(), name);
    let family = egui::FontFamily::Name(name.into());
    let known = painter.ctx().fonts(|f| f.families().contains(&family));
    egui::FontId::new(size, if known { family } else { egui::FontFamily::Proportional })
}

fn spaced(text: &str) -> String {
    text.chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" ")
}

/// Silvester „klassisch“: Schwarz, doppelter Goldrahmen, Jahreszahl in Serifenschrift,
/// darunter Stunden : Minuten : Sekunden. Um 00:00 Feuerwerk mit Glückwunsch.
pub fn paint_classic(painter: &egui::Painter, rect: Rect, now_ms: u64, target_ms: Option<u64>) {
    let Some(target) = target_ms else {
        classic_scene(painter, rect, now_ms, target_ms, None, 1.0);
        return;
    };
    let video = FIREWORK_VIDEO.lock().ok().and_then(|v| v.clone());
    // Video schon 15 s vorher unsichtbar starten, damit um 00:00 sofort Bild da ist.
    if now_ms < target && now_ms + 15_000 >= target
        && let Some(path) = &video
    {
        let mut hidden = painter.clone();
        hidden.set_opacity(0.004);
        media_background(&hidden, rect, path, 0);
    }
    const CROSSFADE_MS: f32 = 2200.0;
    const TEXT_DELAY_MS: f32 = 900.0;
    const TEXT_FADE_MS: f32 = 1800.0;
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    if now_ms >= target && ((now_ms - target) as f32) < TEXT_DELAY_MS + TEXT_FADE_MS {
        // Weicher Übergang: Countdown blendet aus, Feuerwerk blendet ein, danach die Schrift.
        let since = (now_ms - target) as f32;
        let fade_in = ease(since / CROSSFADE_MS);
        let text = ease((since - TEXT_DELAY_MS) / TEXT_FADE_MS);
        let mut new_year = painter.clone();
        new_year.multiply_opacity(fade_in);
        classic_scene(&new_year, rect, now_ms, target_ms, Some(true), text);
        if fade_in < 1.0 {
            let mut old = painter.clone();
            old.multiply_opacity(1.0 - fade_in);
            classic_scene(&old, rect, target, target_ms, Some(false), 1.0);
        }
        painter.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        return;
    }
    classic_scene(painter, rect, now_ms, target_ms, None, 1.0);
}

/// `force`: Some(true) = Neujahrsbild, Some(false) = Countdown, None = nach Uhrzeit.
fn classic_scene(
    painter: &egui::Painter,
    rect: Rect,
    now_ms: u64,
    target_ms: Option<u64>,
    force: Option<bool>,
    text_alpha: f32,
) {
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(rect));
    let h = rect.height();
    let w = rect.width();
    let at = |fy: f32| rect.top() + h * fy;
    let cx = rect.center().x;
    let target = target_ms.unwrap_or(0);
    let celebrating = force.unwrap_or_else(|| target_ms.is_some_and(|t| now_ms >= t));
    let year = {
        use chrono::Datelike;
        chrono::DateTime::from_timestamp_millis(target as i64)
            .map(|d| d.with_timezone(&chrono::Local).year())
            .unwrap_or_else(|| chrono::Local::now().year() + 1)
    };
    let line = |y: f32, half: f32, alpha: f32| {
        painter.line_segment(
            [Pos2::new(cx - half, y), Pos2::new(cx + half, y)],
            Stroke::new((h / 1000.0).max(0.6), CHAMPAGNE.gamma_multiply(alpha)),
        );
    };

    if celebrating {
        let video = FIREWORK_VIDEO.lock().ok().and_then(|v| v.clone());
        match video {
            Some(path) => media_background(&painter, rect, &path, 90),
            None => paint(&painter, rect, now_ms, target_ms),
        }
        // Mitte stark abdunkeln, Rand bleibt hell – Schrift gut lesbar
        radial(&painter, Pos2::new(cx, at(0.6)), w * 0.45, h * 0.5, Color32::from_black_alpha(215), Color32::from_black_alpha(0));
        let gold = Color32::from_rgb(226, 200, 146);
        let ivory = Color32::from_rgb(246, 240, 226);
        let mut painter = painter.clone();
        painter.multiply_opacity(text_alpha);
        shadowed(&painter, Pos2::new(cx, at(0.37)), &year.to_string(), font(&painter, SERIF, h * 0.37), gold);
        painter.line_segment(
            [Pos2::new(cx - w * 0.1, at(0.635)), Pos2::new(cx + w * 0.1, at(0.635))],
            Stroke::new((h / 540.0).max(1.0), Color32::from_rgb(200, 175, 125)),
        );
        shadowed(&painter, Pos2::new(cx, at(0.725)), "Frohes neues Jahr", font(&painter, SERIF, h * 0.12), ivory);
        shadowed(&painter, Pos2::new(cx, at(0.845)), "இனிய புத்தாண்டு வாழ்த்துக்கள்", egui::FontId::proportional(h * 0.068), ivory);
        painter.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        return;
    }

    let background = SILVESTER_BACKGROUND.lock().ok().and_then(|v| v.clone());
    match background {
        Some(path) => media_background(&painter, rect, &path, 150),
        None => {
            // tiefes Nachtblau mit warmem Goldschimmer von unten und langsam schwebendem Goldstaub
            gradient(&painter, rect, Color32::from_rgb(9, 11, 24), Color32::from_rgb(3, 3, 8));
            let t = (now_ms % 3_600_000) as f64 / 1000.0;
            let breathe = 0.9 + 0.1 * (t * 0.3).sin() as f32;
            radial(
                &painter,
                Pos2::new(cx, rect.bottom() + h * 0.25),
                w * 0.56,
                h * 0.9,
                Color32::from_rgba_unmultiplied(92, 70, 30, (150.0 * breathe) as u8),
                Color32::from_rgba_unmultiplied(0, 0, 0, 0),
            );
            for i in 0..70u64 {
                let seed = 50_000 + i;
                let speed = 0.004 + rnd(seed, 1) as f64 * 0.01;
                let y = (rnd(seed, 2) as f64 - t * speed).rem_euclid(1.05) as f32 - 0.02;
                let x = rnd(seed, 3) + ((t * 0.2 + rnd(seed, 4) as f64 * 6.0).sin() as f32) * 0.006;
                let twinkle = 0.55 + 0.45 * ((t * (0.6 + rnd(seed, 5) as f64) + i as f64).sin() as f32);
                let radius = (1.2 + rnd(seed, 6).powi(3) * 4.8) * (h / 1080.0).max(0.2);
                let alpha = (0.15 + 0.4 * twinkle) * if radius > 4.0 { 0.45 } else { 1.0 };
                painter.circle_filled(
                    Pos2::new(rect.left() + x * w, rect.top() + y * h),
                    radius,
                    Color32::from_rgba_unmultiplied(230, 200, 140, (alpha * 255.0) as u8),
                );
            }
        }
    }
    // doppelter, feiner Goldrahmen
    let stroke = (h / 1000.0).max(0.6);
    painter.rect_stroke(rect.shrink(h * 0.025), 0.0, Stroke::new(stroke, CHAMPAGNE.gamma_multiply(0.45)), egui::StrokeKind::Inside);
    painter.rect_stroke(rect.shrink(h * 0.037), 0.0, Stroke::new(stroke, CHAMPAGNE.gamma_multiply(0.2)), egui::StrokeKind::Inside);

    painter.text(Pos2::new(cx, at(0.215)), egui::Align2::CENTER_CENTER, spaced("JESUS MIRACLE HANDS MINISTRIES"), font(&painter, CAPS, h * 0.03), CHAMPAGNE_SOFT);
    line(at(0.265), w * 0.085, 0.7);
    painter.text(Pos2::new(cx, at(0.415)), egui::Align2::CENTER_CENTER, year.to_string(), font(&painter, SERIF, h * 0.31), CHAMPAGNE);
    line(at(0.645), w * 0.085, 0.7);

    let seconds = target.saturating_sub(now_ms).div_ceil(1000);
    let parts = [
        (format!("{:02}", seconds / 3600), "STUNDEN"),
        (format!("{:02}", seconds / 60 % 60), "MINUTEN"),
        (format!("{:02}", seconds % 60), "SEKUNDEN"),
    ];
    for (i, (value, label)) in parts.iter().enumerate() {
        let x = cx + (i as f32 - 1.0) * w * 0.145;
        painter.text(Pos2::new(x, at(0.745)), egui::Align2::CENTER_CENTER, value, font(&painter, THIN, h * 0.1), IVORY);
        painter.text(Pos2::new(x, at(0.83)), egui::Align2::CENTER_CENTER, spaced(label), font(&painter, CAPS, h * 0.019), CHAMPAGNE_SOFT);
    }
    painter.ctx().request_repaint_after(std::time::Duration::from_millis(50));
}

/// Mitternacht aus dem Countdown des Designs.
pub fn target(scene: &crate::core::design::DesignDocument) -> Option<u64> {
    scene.layers.iter().find_map(|layer| match &layer.content {
        crate::core::design::LayerContent::Countdown(countdown) => countdown.target_unix_ms,
        _ => None,
    })
}
