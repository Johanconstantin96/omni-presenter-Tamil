use super::*;

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/song_sites/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn song_sites_tcs_search_finds_song_pages() {
    let hits = parse_search(Site::TamilChristianSongs, &fixture("tcs_search.html"), "uyirodu ezhundhavarae");
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|h| h.url.starts_with("https://tamilchristiansongs.in/lyrics/")));
    assert!(
        hits.iter().take(4).any(|h| h.url.ends_with("/lyrics/uyirodu-ezhundhavarae/")),
        "{hits:#?}"
    );
}

#[test]
fn song_sites_tcs_song_pairs_tamil_and_transliteration() {
    let song = extract_song(&fixture("tcs_song.html"), Some(Site::TamilChristianSongs)).unwrap();
    println!("{}\n---\n{}", song.title, song.text);
    assert_eq!(song.title, "Uyirodu Ezhundhavarae");
    assert!(song.has_transliteration);
    let stanzas: Vec<&str> = song.text.split("\n\n").collect();
    assert_eq!(stanzas.len(), 6, "Refrain + 5 Strophen");
    assert!(stanzas[0].starts_with("#*Refrain\n"), "{:?}", &stanzas[0][..40.min(stanzas[0].len())]);
    assert!(stanzas[0].contains("எழுந்தவரே"));
    assert!(stanzas[0].contains("\u{200D}\nUyirodu Ezhundhavarae"));
    assert!(stanzas[1].starts_with("#*Strophe\nமரணத்தை ஜெயித்தவரே"), "Nummer entfernt");
    assert!(stanzas[1].contains("\nMaranathai Jeyithavarae"));
    // Tanglish: jedes Wort groß
    assert!(song.text.contains("Ummai Aradhanai Seikiroam"));
    assert!(song.text.contains("Sarva Vallavarae Ummai"), "{}", song.text);
}

#[test]
fn song_sites_christsquare_search_and_song() {
    let hits = parse_search(Site::ChristSquare, &fixture("cs_search.html"), "uyirodu");
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|h| h.url.starts_with("https://www.christsquare.com/tamil-christian-songs/")));
    let song = extract_song(&fixture("cs_song.html"), Some(Site::ChristSquare)).unwrap();
    println!("{} / {}\n---\n{}", song.title, song.artist, song.text);
    assert_eq!(song.title, "Azhage");
    assert!(song.artist.contains("Suresh Jebaraj"));
    assert!(song.text.starts_with("காலங்கள் உருவாகுமுன் என்னைக்கண்டீரே"));
    assert!(song.has_transliteration, "Umschrift aus „Lyrics in English“");
    assert!(song.text.contains("\u{200D}\nKaalangal Uruvaagumun Ennaikkandeere"));
}

#[test]
fn song_sites_chordsver_search_and_song() {
    let hits = parse_search(Site::ChordsVer, &fixture("cv_search.html"), "ebenesarae");
    assert_eq!(hits.first().map(|h| h.url.as_str()), Some("https://www.chordsver.com/john-jebaraj/ebenesarae-lyrics-chords"));
    let song = extract_song(&fixture("cv_song.html"), Some(Site::ChordsVer)).unwrap();
    println!("{} / {}\n---\n{}", song.title, song.artist, song.text);
    assert_eq!(song.title, "Ebenesarae");
    assert_eq!(song.artist, "John Jebaraj");
    assert!(song.text.contains("நானும் என் வீடும்"));
    assert!(!song.text.contains("Dm"), "Akkorde entfernt");
}

#[test]
fn song_sites_chord_lines_are_detected() {
    assert!(is_chord_line("Dm       C"));
    assert!(is_chord_line("  Bb     C      Dm"));
    assert!(is_chord_line("KEY: Dm | [136 BPM]"));
    assert!(is_chord_line("F#m7 G/B Asus4"));
    assert!(!is_chord_line("Ebenesarae Ebenesarae"));
    assert!(!is_chord_line("Am I alone"));
}


#[test]
fn song_sites_spelling_variants_find_the_usual_tanglish() {
    let v = word_variants("ujirodu");
    assert!(v.contains(&"uyirodu".to_string()), "{v:?}");
    let v = word_variants("ezhunthavare");
    assert!(v.iter().any(|w| w == "ezhundhavare" || w == "ezhunthavarae"), "{v:?}");
    let q = query_variants("ujirodu ezhunthavare");
    assert!(q.contains(&"uyirodu".to_string()), "{q:?}");
    assert_eq!(spelling_key("Ezhundhavarae"), spelling_key("elunthavare"));
    assert!(similarity("ujirodu ezhunthavare", "Uyirodu Ezhundhavarae") > 0.99);
    assert!(similarity("ujirodu ezhunthavare", "Naan Uyirodu Irukkum") < 0.6);
}

#[test]
fn song_sites_links_are_recognised() {
    assert_eq!(site_for_url("https://www.christsquare.com/tamil-christian-songs/x/"), Some(Site::ChristSquare));
    assert_eq!(site_for_url("https://tamilchristiansongs.in/lyrics/x/"), Some(Site::TamilChristianSongs));
    assert_eq!(site_for_url("https://example.org/lied"), None);
    // unbekannte Seite: allgemeine Erkennung funktioniert auch ohne Seitenangabe
    let song = extract_song(&fixture("tcs_song.html"), None).unwrap();
    assert!(song.has_transliteration);
}

#[test]
fn song_sites_tanglish_words_are_capitalised() {
    assert_eq!(capitalize_words("ummai aaradhanai seygirom (2)"), "Ummai Aaradhanai Seygirom (2)");
    assert_eq!(capitalize_words("alleluya osannaa – (4)"), "Alleluya Osannaa – (4)");
    assert_eq!(capitalize_words("en Yesu-vae"), "En Yesu-Vae");
}
