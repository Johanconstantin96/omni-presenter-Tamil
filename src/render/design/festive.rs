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

/// Vor Mitternacht ohne Vers; ab 00:00 Glückwunsch + Vers. Ältere Silvester-Designs:
/// Uhr und „Noch bis …“ nach Mitternacht ausblenden.
pub fn foreground(
    scene: &crate::core::design::DesignDocument,
    now_ms: u64,
) -> crate::core::design::DesignDocument {
    use crate::core::design::LayerContent;
    let mut fg = scene.clone();
    fg.background_mode = "transparent".into();
    let celebrating = target(scene).is_some_and(|target| now_ms >= target);
    fg.layers.retain(|layer| {
        if layer.name == "Vers" {
            return celebrating;
        }
        if !celebrating {
            return true;
        }
        match &layer.content {
            LayerContent::Clock { .. } => false,
            LayerContent::Text(text) => !text.starts_with("Noch bis"),
            _ => true,
        }
    });
    fg
}

/// Thuthi: Pfad eines echten Feuerwerk-Videos aus den Medien (jedes Bild aus frame.rs gesetzt).
pub static FIREWORK_VIDEO: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Schlichter Hintergrund: Schwarz mit warmem Schimmer; ab 00:00 echtes Feuerwerk-Video,
/// falls vorhanden, sonst das gezeichnete Feuerwerk.
pub fn paint_elegant(painter: &egui::Painter, rect: Rect, now_ms: u64, target_ms: Option<u64>) {
    let celebrating = target_ms.is_some_and(|target| now_ms >= target);
    let video = FIREWORK_VIDEO.lock().ok().and_then(|v| v.clone());
    if celebrating {
        if let Some(path) = video {
            let mut theme = crate::core::models::PresentationTheme::default();
            theme.bg_type = "video".into();
            theme.options.video.path = path;
            theme.options.video.repeat = true;
            theme.options.video.paused = false;
            crate::render::paint_theme_bg(painter, rect, &theme, 0.0);
            // leicht abdunkeln, damit der Text gut lesbar bleibt
            painter.rect_filled(rect, 0.0, Color32::from_black_alpha(90));
            painter.ctx().request_repaint_after(std::time::Duration::from_millis(33));
            return;
        }
        paint(painter, rect, now_ms, target_ms);
        return;
    }
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(rect));
    painter.rect_filled(rect, 0.0, Color32::BLACK);
    let t = (now_ms % 600_000) as f32 / 1000.0;
    let breathe = 0.85 + 0.15 * (t * 0.35).sin();
    glow(
        &painter,
        Pos2::new(rect.center().x, rect.bottom() + rect.height() * 0.35),
        rect.width() * 0.55,
        Color32::from_rgba_unmultiplied(120, 92, 40, (70.0 * breathe) as u8),
    );
    painter.ctx().request_repaint_after(std::time::Duration::from_millis(100));
}

/// Mitternacht aus dem Countdown des Designs.
pub fn target(scene: &crate::core::design::DesignDocument) -> Option<u64> {
    scene.layers.iter().find_map(|layer| match &layer.content {
        crate::core::design::LayerContent::Countdown(countdown) => countdown.target_unix_ms,
        _ => None,
    })
}
