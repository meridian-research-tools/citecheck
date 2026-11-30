use crate::testutil::build_docx;
use crate::*;

const APA_MD: &str = "# Study\n\nMilk quality has been studied (Smith & Jones, 2020). Yılmaz and Çelik (2019) found aflatoxin. See also (Brown, 2018).\n\n## Kaynakça\n\n- Smith, J. A., & Jones, B. (2020). Deep learning for food safety. *Journal of Food Science*, 85(3), 123-134. https://doi.org/10.1111/1750-3841.15000\n- Yılmaz, Ş., & Çelik, Ö. (2019). Süt ürünlerinde aflatoksin düzeyinin belirlenmesi. *Gıda Dergisi*, 44(2), 201-210.\n- Brown, T. (2018). Cheese ripening. Dairy Journal, 5, 1-9.\n";

#[test]
fn markdown_apa_turkish() {
    let d = parse_markdown(APA_MD);
    assert_eq!(d.references.len(), 3);
    assert_eq!(d.references[0].doi.as_deref(), Some("10.1111/1750-3841.15000"));
    assert_eq!(d.references[1].authors, vec!["Yılmaz", "Çelik"]);
    assert_eq!(d.references[1].container.as_deref(), Some("Gıda Dergisi"));
    let ys: Vec<_> = d.citations.iter().map(|c| (c.authors[0].clone(), c.year.clone().unwrap())).collect();
    assert!(ys.contains(&("Smith".into(), "2020".into())));
    assert!(ys.contains(&("Yılmaz".into(), "2019".into())));
    assert!(ys.contains(&("Brown".into(), "2018".into())));
}

#[test]
fn markdown_ieee() {
    let src = "Text [1], more [2-3].\n\n## References\n\n1. A. Kaya, \"Title one,\" J. A, vol. 1, no. 2, pp. 3-4, 2020.\n2. B. Demir, \"Title two,\" J. B, vol. 5, pp. 6-7, 2019.\n3. C. Lee, \"Title three,\" J. C, 2018.\n";
    let d = parse_markdown(src);
    assert_eq!(d.references.len(), 3);
    assert_eq!(d.references[2].number, Some(3));
    assert_eq!(d.citations.len(), 2);
    assert_eq!(d.citations[1].numbers, vec![2, 3]);
}

#[test]
fn docx_with_footnote_and_numbered_refs() {
    let bytes = build_docx(
        &[
            ("Introduction", Some("Heading1"), false),
            ("Heated milk changes proteins [1]. Further evidence exists [2].", None, false),
            ("References", Some("Heading1"), false),
            ("A. Kaya, \"Heat and milk,\" Dairy J., vol. 1, pp. 3-4, 2020.", None, true),
            ("B. Demir, \"Proteins in cheese,\" Food J., vol. 2, pp. 5-6, 2019.", None, true),
            ("Appendix", Some("Heading1"), false),
            ("Not a reference entry at all in appendix.", None, false),
        ],
        &["Also see [2] and Brown (2018)."],
    );
    let d = parse_docx_bytes(&bytes).unwrap();
    assert_eq!(d.references.len(), 2);
    assert_eq!(d.references[0].number, Some(1));
    assert_eq!(d.references[1].number, Some(2));
    assert_eq!(d.citations.iter().filter(|c| c.kind == CitationKind::Numeric).count(), 3);
    assert!(d.citations.iter().any(|c| c.authors == vec!["Brown".to_string()]));
}

#[test]
fn docx_turkish_chars_survive() {
    let bytes = build_docx(
        &[
            ("Giriş (Öztürk ve Şahin, 2021).", None, false),
            ("Kaynakça", Some("Heading1"), false),
            ("Öztürk, Ğ., & Şahin, İ. (2021). Çiğ sütte mikrobiyal yük. Türk Veteriner Dergisi, 3(1), 1-10.", None, false),
        ],
        &[],
    );
    let d = parse_docx_bytes(&bytes).unwrap();
    assert_eq!(d.references[0].authors, vec!["Öztürk", "Şahin"]);
    assert_eq!(d.citations[0].authors, vec!["Öztürk", "Şahin"]);
    assert_eq!(d.references[0].title.as_deref(), Some("Çiğ sütte mikrobiyal yük"));
}

#[test]
fn mixed_styles_in_one_list() {
    let src = "Body (Smith, 2020) and [2].\n\nReferences\n\nSmith, J. (2020). A title here. Some Journal, 1(1), 1-2.\n[2] C. Lee, \"Another title,\" J. C, 2018.\n";
    let d = parse_markdown(src);
    assert_eq!(d.references.len(), 2);
    assert_eq!(d.references[1].number, Some(2));
}

#[test]
fn pasted_text_without_heading() {
    let d = parse_text("Smith, J. (2020). A title here. Some Journal, 1(1), 1-2.\nLee, C. (2018). Another title. Other Journal, 2, 3-4.");
    assert_eq!(d.references.len(), 2);
}

#[test]
fn unsupported_and_corrupt() {
    assert!(parse_bytes("x.pdf", b"").is_err());
    assert!(parse_bytes("x.docx", b"not a zip").is_err());
}

#[test]
fn read_only_file_untouched() {
    let dir = std::env::temp_dir().join("citecheck_ro_test.md");
    std::fs::write(&dir, APA_MD).unwrap();
    let before = std::fs::read(&dir).unwrap();
    let _ = parse_file(&dir).unwrap();
    assert_eq!(before, std::fs::read(&dir).unwrap());
    let _ = std::fs::remove_file(&dir);
}
