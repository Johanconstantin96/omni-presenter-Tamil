
#[test]
fn chroma_only_on_marked_monitor_and_leaked_green_is_removed() {
    use crate::core::preferences::{AppSettings, CHROMA_BACKGROUND, PhysicalBackground};
    let mut settings = AppSettings::default();
    settings.chroma_monitors = vec!["\\\\.\\DISPLAY3".into()];
    settings
        .monitor_backgrounds
        .insert("\\\\.\\DISPLAY1".into(), CHROMA_BACKGROUND.clone());
    settings.normalize();
    assert!(settings.is_chroma_monitor("\\\\.\\DISPLAY3"));
    assert!(!settings.is_chroma_monitor("\\\\.\\DISPLAY1"));
    assert_eq!(settings.wallpaper_for_monitor("\\\\.\\DISPLAY3"), &CHROMA_BACKGROUND);
    assert_ne!(settings.wallpaper_for_monitor("\\\\.\\DISPLAY1"), &CHROMA_BACKGROUND);
    assert_ne!(settings.wallpaper_for_monitor("\\\\.\\DISPLAY4"), &CHROMA_BACKGROUND);
    assert_eq!(
        settings.stored_wallpaper_for_monitor("\\\\.\\DISPLAY3"),
        &PhysicalBackground::default()
    );
}

#[test]
fn tamil_only_filter_keeps_tamil_lines() {
    use crate::core::lyric_filter::{LyricFilter, apply};
    let text = "//ref-pos: below\nகர்த்தர் நல்லவர்\nKarthar nallavar\n\u{200D}\nDer Herr ist gut\nநியாயாதிபதிகள் · Richter 11.36";
    let out = apply(text, LyricFilter::TamilOnly);
    assert_eq!(out, "//ref-pos: below\nகர்த்தர் நல்லவர்\nநியாயாதிபதிகள் · Richter 11.36");
}
