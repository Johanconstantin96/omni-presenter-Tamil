use super::*;

#[test]
#[ignore = "Thuthi: nur Luther 1912 + Tamil O.V., portugiesische Testdaten"]
fn bundled_chapters_references_and_ranges_are_real() {
    let bible = BibleLibrary::default()
        .get(DEFAULT_BIBLE)
        .unwrap();
    assert_eq!(bible.books.len(), 66);
    assert_eq!(bible.chapter(16, 10).unwrap().len(), 3);
    let ester = bible.passage(16, 10, 2, 2).unwrap();
    assert!(ester.content.contains("Mardoqueu") || ester.content.contains("Mordecai"));
    assert!(ester.content.ends_with("Ester 10:2"));
    assert_ne!(ester.content, bible.passage(42, 3, 16, 16).unwrap().content);
    assert_eq!(bible.reference("1 João 2:1-3"), Some((61, 2, 1, 3)));
    assert_eq!(bible.reference("Jo3.16"), Some((42, 3, 16, 16)));
    assert!(bible.reference("Livro inexistente 1:1").is_none());
}

#[test]
fn imports_reject_invalid_content_and_accept_nested_arrays() {
    assert!(BibleTranslation::from_json(br#"{"books":[]}"#, "NAA", "Nova Almeida").is_err());
    let books: Vec<_> = BOOK_NAMES.iter().map(|name| serde_json::json!({"name":name,"chapters":[["Um versículo", "Outro versículo"]]})).collect();
    let translation = BibleTranslation::from_json(
        &serde_json::to_vec(&books).unwrap(),
        "TESTE",
        "Tradução teste",
    )
    .unwrap();
    assert_eq!(
        translation.passage(16, 1, 1, 2).unwrap().content,
        "Um versículo\nOutro versículo\nEster 1:1–2"
    );
    let mut broken = serde_json::to_value(&books).unwrap();
    broken[0]["chapters"][0][0] = serde_json::json!(42);
    assert!(
        BibleTranslation::from_json(&serde_json::to_vec(&broken).unwrap(), "TESTE", "Teste")
            .is_err()
    );

    // Test UTF-8 BOM stripping
    let mut bom_bytes = vec![0xef, 0xbb, 0xbf];
    bom_bytes.extend(serde_json::to_vec(&books).unwrap());
    let bom_res = BibleTranslation::from_json(&bom_bytes, "PT_AA", "Almeida Atualizada");
    assert!(bom_res.is_ok());
    assert_eq!(bom_res.unwrap().id, "PT_AA");
}

#[test]
#[ignore = "Thuthi: nur Luther 1912 + Tamil O.V., portugiesische Testdaten"]
fn bundled_bibles_load_cleanly_with_metadata() {
    let lib = BibleLibrary::default();
    let catalog = lib.catalog();
    assert!(!catalog.is_empty());
    let ara = lib.get("ARA");
    assert!(ara.is_some(), "Default bible ARA must load successfully");
    assert_eq!(ara.as_ref().unwrap().books[0].name, "Gênesis");
    assert_eq!(ara.as_ref().unwrap().books[42].name, "João");

    let kjv = lib.get("KJV");
    assert!(kjv.is_some(), "English KJV bible must load successfully");
    assert_eq!(kjv.as_ref().unwrap().books[0].name, "Genesis");
    assert_eq!(kjv.as_ref().unwrap().books[42].name, "John");
    assert_eq!(kjv.as_ref().unwrap().reference("John 3:16"), Some((42, 3, 16, 16)));

    let rvr = lib.get("RVR1960");
    assert!(rvr.is_some(), "Spanish RVR1960 bible must load successfully");
    assert_eq!(rvr.as_ref().unwrap().books[0].name, "Génesis");
    assert_eq!(rvr.as_ref().unwrap().books[42].name, "San Juan");
    assert_eq!(rvr.as_ref().unwrap().reference("San Juan 3:16"), Some((42, 3, 16, 16)));
    assert_eq!(rvr.as_ref().unwrap().reference("Juan 3:16"), Some((42, 3, 16, 16)));

    for (id, name) in &catalog {
        assert!(!id.is_empty());
        assert!(!name.is_empty());
        assert_ne!(name, "Bíblia em português", "Bibles should have real translation names: {}", id);
    }
}


#[test]
fn parallel_translation_sits_above_bottom_reference_and_strips_cleanly() {
    use crate::core::bible::{
        BibleReferencePosition, BibleSettings, merge_parallel_translation, strip_parallel_translation,
    };
    let mut settings = BibleSettings::default();
    settings.parallel_on_top = false;
    settings.reference_position = BibleReferencePosition::BelowVerse;
    let primary = "//ref-pos: below\nதேவன் உலகத்தில் அன்புகூர்ந்தார்\nயோவான் 3:16";
    let merged = merge_parallel_translation(&settings, primary, true, "Also hat Gott die Welt geliebt");
    let lines: Vec<&str> = merged.lines().collect();
    assert_eq!(lines.last(), Some(&"யோவான் 3:16"));
    assert!(merged.contains("\u{200D}Also hat Gott die Welt geliebt"));
    assert_eq!(strip_parallel_translation(&merged), primary);
}

#[test]
fn reference_query_accepts_space_slash_comma_and_dot() {
    use crate::core::bible::normalize_reference_query;
    assert_eq!(normalize_reference_query("Psalm 102 2"), "Psalm 102:2");
    assert_eq!(normalize_reference_query("Psalm 102/2"), "Psalm 102:2");
    assert_eq!(normalize_reference_query("Psalm 102,2"), "Psalm 102:2");
    assert_eq!(normalize_reference_query("Psalm 102.2"), "Psalm 102.2");
    assert_eq!(normalize_reference_query("1. Mose 3 15"), "1. Mose 3:15");
    assert_eq!(normalize_reference_query("Psalm 23"), "Psalm 23");
    assert_eq!(normalize_reference_query("Johannes 3 16-18"), "Johannes 3:16-18");
}

#[test]
fn parallel_translation_on_top_keeps_reference_at_bottom() {
    use crate::core::bible::{
        BibleReferencePosition, BibleSettings, merge_parallel_translation, strip_parallel_translation,
    };
    let mut settings = BibleSettings::default();
    settings.parallel_on_top = true;
    settings.reference_position = BibleReferencePosition::BelowVerse;
    let primary = "//ref-pos: below\nAlso hat Gott die Welt geliebt\nJohannes 3:16";
    let merged = merge_parallel_translation(&settings, primary, true, "தேவன் அன்புகூர்ந்தார்");
    let lines: Vec<&str> = merged.lines().collect();
    assert_eq!(lines[0], "//ref-pos: below");
    assert_eq!(lines[1], "\u{200D}தேவன் அன்புகூர்ந்தார்");
    assert_eq!(lines.last(), Some(&"Johannes 3:16"));
    assert_eq!(strip_parallel_translation(&merged), primary);
}

#[test]
fn reference_accepts_unique_book_prefix() {
    use crate::core::bible::{BibleBook, BibleTranslation};
    let book = |name: &str, abbrev: &str| BibleBook {
        name: name.into(),
        abbrev: abbrev.into(),
        chapters: vec![vec!["a".into(), "b".into(), "c".into()]; 3],
    };
    let mut books: Vec<BibleBook> = (0..66).map(|i| book(&format!("Buch{i}"), &format!("b{i}"))).collect();
    books[3] = book("4. Mose", "4Mo");
    books[65] = book("Offenbarung", "Offb");
    let bible = BibleTranslation { id: "T".into(), name: "Test".into(), books };
    assert_eq!(bible.reference("4mo"), Some((3, 1, 1, 1)));
    assert_eq!(bible.reference("4mos 2"), Some((3, 2, 1, 1)));
    assert_eq!(bible.reference("offenb 3 2"), Some((65, 3, 2, 2)));
}

#[test]
fn tamil_ov_is_bundled_default_parallel() {
    use crate::core::bible::{BibleLibrary, DEFAULT_PARALLEL_BIBLE};
    assert_eq!(DEFAULT_PARALLEL_BIBLE, "OV1957");
    let lib = BibleLibrary::default();
    let ov = lib.get("OV1957").expect("Tamil O.V. fehlt");
    assert_eq!(ov.books.len(), 66);
    let john = &ov.books[42].chapters[0][0];
    assert!(john.contains("தேவனாயிருந்தது"), "{john}");
    assert!(lib.get("IRVTAM").is_none(), "IRV darf nicht mehr gebündelt sein");
    assert!(lib.get("SCH1951").is_none(), "Schlachter darf nicht mehr gebündelt sein");
    assert_eq!(crate::core::bible::DEFAULT_BIBLE, "LUTHER1912");
    let luther = lib.get("LUTHER1912").expect("Luther 1912 fehlt");
    assert_eq!(luther.books.len(), 66);
    assert!(luther.books[18].chapters[22][0].contains("Der HERR ist mein Hirte"));
}
