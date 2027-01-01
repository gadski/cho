use cho_core::store::{Kind, PdfInput, Scope};
use cho_core::{Core, Pos};
use std::io::Write;
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;

fn make_epub(dir: &Path) -> PathBuf {
    let path = dir.join("t.epub");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let mut add = |name: &str, body: &str| {
        z.start_file(name, SimpleFileOptions::default()).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    };
    add("META-INF/container.xml", r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="O/p.opf"/></rootfiles></container>"#);
    add("O/p.opf", r#"<package xmlns="http://www.idpf.org/2007/opf" xmlns:dc="http://purl.org/dc/elements/1.1/">
        <metadata><dc:title>Test Book</dc:title><dc:creator>A. Writer</dc:creator><dc:language>en</dc:language></metadata>
        <manifest><item id="n" href="nav.xhtml" properties="nav" media-type="application/xhtml+xml"/>
        <item id="a" href="a.xhtml" media-type="application/xhtml+xml"/><item id="b" href="b%20b.xhtml" media-type="application/xhtml+xml"/></manifest>
        <spine><itemref idref="a"/><itemref idref="b"/></spine></package>"#);
    add("O/nav.xhtml", r#"<html xmlns:epub="x"><body><nav epub:type="toc"><ol><li><a href="a.xhtml">First</a></li>
        <li><a href="a.xhtml#two">Second</a></li><li><a href="b%20b.xhtml">Third</a></li></ol></nav></body></html>"#);
    add("O/a.xhtml", r##"<html><body><p>Alpha beta gamma.</p><h2 id="two">Second</h2><p>It’s a “quoted” word. <a href="b%20b.xhtml#x">go</a></p></body></html>"##);
    add("O/b b.xhtml", r#"<html><body><p>Привет мир.</p><p id="x">Last words.</p></body></html>"#);
    z.finish().unwrap();
    path
}

fn setup() -> (tempfile::TempDir, Core, String) {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(&dir.path().join("lib"), "book://localhost").unwrap();
    let id = core.import(&make_epub(dir.path())).unwrap().id;
    (dir, core, id)
}

#[test]
fn imports_and_splits_into_chapters() {
    let (_dir, core, id) = setup();
    let book = core.book(&id).unwrap();
    assert_eq!((book.title.as_str(), book.author.as_str()), ("Test Book", "A. Writer"));
    let ch = core.chapters(&id).unwrap();
    assert_eq!(ch.len(), 3);
    assert_eq!(ch[1].start, Pos { section: 0, offset: 18 });
    assert_eq!(ch[1].end, ch[2].start);
    assert!(core.text(&id, ch[1].start, ch[1].end).unwrap().starts_with("Second\nIt’s"));
    assert_eq!(core.resolve_link(&id, 0, "b%20b.xhtml#x").unwrap(), Some(Pos { section: 1, offset: 12 }));
    assert_eq!(core.resolve_link(&id, 0, "https://e.com").unwrap(), None);
}

#[test]
fn saves_and_finds_highlights() {
    let (dir, core, id) = setup();
    let h = core.add_highlight(&id, 1, 0, 12, "yellow", "").unwrap();
    assert_eq!((h.text.as_str(), h.start, h.end), ("Привет мир.", 0, 11));
    assert_eq!(h.chapter.as_deref(), Some("Third"));
    // The same passage again recolours it instead of stacking a second one.
    assert_eq!(core.add_highlight(&id, 1, 0, 11, "blue", "hm").unwrap().id, h.id);
    // A comment without colour leaves the colour of a highlight alone, and a colour can be added to it later.
    assert_eq!(core.add_highlight(&id, 1, 0, 11, "none", "").unwrap().color, "blue");
    let bare = core.add_highlight(&id, 1, 0, 6, "none", "why?").unwrap();
    let coloured = core.add_highlight(&id, 1, 0, 6, "yellow", "").unwrap();
    assert_eq!((bare.color.as_str(), coloured.color.as_str(), coloured.note.as_str()), ("none", "yellow", "why?"));
    core.delete_highlight(&bare.id).unwrap();
    assert_eq!(core.highlights(None, "ПРИВЕТ hm").unwrap().len(), 1);
    assert_eq!(core.highlights(Some(&id), "nothing").unwrap().len(), 0);
    assert!(core.add_highlight(&id, 1, 11, 12, "yellow", "").is_err());

    // A note on the page has no passage. Two of them can stand beside the same line, also when it is highlighted.
    let one = core.add_highlight(&id, 1, 0, 11, "page-left", "one").unwrap();
    let two = core.add_highlight(&id, 1, 0, 11, "page-left", "two").unwrap();
    assert!(one.id != two.id && one.id != h.id && one.text.is_empty());
    assert_eq!(core.add_highlight(&id, 1, 0, 11, "none", "").unwrap().id, h.id);
    assert_eq!(core.highlights(Some(&id), "привет").unwrap().len(), 1);
    assert!(core.highlights_markdown(None).unwrap().contains("hm\n\none\n\ntwo\n\n"));
    core.delete_highlight(&one.id).unwrap();
    core.delete_highlight(&two.id).unwrap();
    // Words highlighted inside a note do not hide it from the search.
    let shown = core.add_highlight(&id, 1, 0, 11, "page-left", "so ==very== true").unwrap();
    assert_eq!(core.highlights(Some(&id), "so very true").unwrap().len(), 1);
    core.delete_highlight(&shown.id).unwrap();

    let md = core.highlights_markdown(None).unwrap();
    assert_eq!(md, "# Test Book\n\nA. Writer\n\n## Third\n\n> Привет мир.\n\nhm\n\n");

    // Removing a book hides its highlights, and importing it again brings them back.
    core.remove(&id).unwrap();
    assert!(core.highlights(None, "").unwrap().is_empty() && core.books().unwrap().is_empty());
    core.import(&dir.path().join("t.epub")).unwrap();
    assert_eq!(core.highlights(None, "").unwrap()[0].color, "blue");
}

#[test]
fn searches_with_plain_quotes_across_whitespace() {
    let (_dir, core, id) = setup();
    let hits = core.search(&id, "it's A \"quoted\"", Scope::All, 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].section, hits[0].start), (0, 25));
    assert_eq!(hits[0].chapter.as_deref(), Some("Second"));
    assert_eq!(core.search(&id, "МИР", Scope::All, 10).unwrap().len(), 1);
}

#[test]
fn tracks_position_and_what_was_read() {
    let (_dir, core, id) = setup();
    core.set_position(&id, Pos { section: 1, offset: 0 }).unwrap();
    assert_eq!(core.position(&id).unwrap(), Some(Pos { section: 1, offset: 0 }));
    let progress = core.book(&id).unwrap().progress;
    assert!(progress > 0.5 && progress < 0.8, "{progress}");

    assert!(!core.record_reading(&id, 0, 0, 10, 100).unwrap(), "a flipped page is not read");
    assert!(core.record_reading(&id, 0, 0, 10, 5000).unwrap());
    assert!(core.record_reading(&id, 0, 14, 17, 5000).unwrap());
    assert_eq!(core.read_ranges(&id).unwrap(), [(0, 0, 10), (0, 14, 17)]);
    assert!(core.record_reading(&id, 0, 9, 14, 5000).unwrap());
    assert_eq!(core.read_ranges(&id).unwrap(), [(0, 0, 17)]);
    assert_eq!(core.search(&id, "beta", Scope::Read, 9).unwrap().len(), 1);
    assert_eq!(core.search(&id, "beta", Scope::Unread, 9).unwrap().len(), 0);
    assert_eq!(core.search(&id, "мир", Scope::Unread, 9).unwrap().len(), 1);
    let ch = core.chapters(&id).unwrap();
    assert!(core.read_share(&id, ch[0].start, ch[0].end).unwrap() > 0.9);
    assert_eq!(core.read_share(&id, ch[2].start, ch[2].end).unwrap(), 0.0);
    core.record_reading(&id, 1, 12, 20, 5000).unwrap();
    core.mark_read(&id, Pos { section: 1, offset: 4 }).unwrap();
    let whole = core.sections(&id).unwrap()[0].len;
    assert_eq!(core.read_ranges(&id).unwrap(), [(0, 0, whole), (1, 0, 4), (1, 12, 20)]);
}

#[test]
fn indexes_pdf_text_and_keeps_highlights_when_text_shifts() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(dir.path(), "b:").unwrap();
    let file = dir.path().join("Some paper.pdf");
    std::fs::write(&file, b"%PDF-1.7 fake").unwrap();
    let book = core.import(&file).unwrap();
    assert!(!book.indexed && book.title == "Some paper");
    let index = |pages: &[&str]| {
        let pages = pages.iter().map(|s| s.to_string()).collect();
        core.index_pdf(&book.id, PdfInput { pages, ..PdfInput::default() }, None).unwrap()
    };
    index(&["page one", "page two has words"]);
    let h = core.add_highlight(&book.id, 1, 5, 12, "green", "").unwrap();
    core.set_position(&book.id, Pos { section: 1, offset: 5 }).unwrap();
    index(&["cover", "page one", "see page two has words"]);
    let moved = core.highlight(&h.id).unwrap();
    assert_eq!((moved.section, moved.start, moved.text.as_str()), (2, 9, "two has"));
    assert_eq!(core.position(&book.id).unwrap(), Some(Pos { section: 2, offset: 9 }));
}

/// A PDF that was read page by page becomes a book of chapters, and later an improved one.
#[test]
fn turns_pdf_pages_into_chapters_without_losing_places() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(dir.path(), "b:").unwrap();
    let file = dir.path().join("p.pdf");
    std::fs::write(&file, b"%PDF-1.7 fake").unwrap();
    let id = core.import(&file).unwrap().id;
    let pages = ["1\nOne\nThe first chap-\nter goes on over", "2\nthe page.\nTwo\nMore text here."];
    let index = |layout: serde_json::Value| {
        let input = serde_json::json!({
            "title": null, "author": null, "pages": pages, "layout": layout,
            "toc": [{ "depth": 0, "title": "One", "section": 0, "offset": 2 }, { "depth": 0, "title": "Two", "section": 1, "offset": 12 }],
        });
        core.index_pdf(&id, serde_json::from_value::<PdfInput>(input).unwrap(), None).unwrap();
    };
    index(serde_json::Value::Null);
    assert!(!core.book(&id).unwrap().reflowed);
    assert!(core.pdf_starts(&id).unwrap().is_empty());
    let h = core.add_highlight(&id, 0, 10, 25, "yellow", "note").unwrap();
    assert_eq!(h.text, "first chapter");
    core.set_position(&id, Pos { section: 1, offset: 16 }).unwrap();
    core.record_reading(&id, 0, 0, 42, 20_000).unwrap();

    let moved = std::sync::Arc::new(std::sync::Mutex::new(None));
    let seen = moved.clone();
    core.on_moved(move |_, moves| *seen.lock().unwrap() = moves(1, 16, 20));
    let first = serde_json::json!({ "doubts": [{ "page": 1, "why": "table" }], "blocks": [
        { "kind": "heading", "level": 1, "runs": [[0, 2, 5]] },
        { "kind": "p", "runs": [[0, 6, 21], [0, 22, 38], [1, 2, 11]] },
        { "kind": "heading", "level": 1, "runs": [[1, 12, 15]] },
        { "kind": "p", "runs": [[1, 16, 31]], "marks": [[1, 16, 20, "b"], [1, 21, 25, "a", "#p0:2"]] },
    ] });
    let check = |sections: usize| {
        let h = core.highlight(&h.id).unwrap();
        assert_eq!((h.section, h.start, h.end, h.text.as_str(), h.note.as_str()), (0, 8, 21, "first chapter", "note"));
        let at = core.position(&id).unwrap().unwrap();
        assert_eq!(core.text(&id, at, Pos { section: at.section, offset: at.offset + 4 }).unwrap(), "More");
        assert_eq!(core.sections(&id).unwrap().len(), sections);
        assert_eq!(core.resolve_link(&id, 0, "#p1:16").unwrap(), Some(at));
        assert_eq!(core.pdf_where(&id, at).unwrap(), Some((1, 16)));
    };
    index(first.clone());
    assert!(core.book(&id).unwrap().reflowed);
    check(2);
    assert_eq!(*moved.lock().unwrap(), Some((1, 4, 8)));
    let page = core.section_html(&id, 1).unwrap();
    assert_eq!(page.body, "<h1>Two</h1>\n<p><b>More</b> <a href=\"#\" data-href=\"#p0:2\">text</a> here.</p>\n");
    assert_eq!(page.text, "Two\nMore text here.\n");
    let printed = core.pdf_page(&id, 1).unwrap();
    assert_eq!(printed.places.len(), 2);
    assert_eq!(printed.places[0].text, "the page.");
    let starts = core.pdf_starts(&id).unwrap();
    assert_eq!(starts.len(), 2);
    assert_eq!(starts[0], Pos { section: 0, offset: 0 });
    assert_eq!(starts[1], Pos { section: 0, offset: printed.places[0].start });

    // A repair waits until the book is opened again, and has to have the same words.
    assert_eq!(core.pdf_doubts(&id).unwrap(), [1]);
    let (_, blocks) = core.pdf_blocks(&id).unwrap();
    let mut item = blocks[3].clone();
    item.kind = cho_core::layout::BlockKind::Item;
    let mut short = item.clone();
    short.runs[0].2 -= 1;
    assert!(core.add_pdf_check(&id, 1, Some(&[short])).is_err());
    core.add_pdf_check(&id, 1, Some(&[item])).unwrap();
    assert!(core.pdf_doubts(&id).unwrap().is_empty());
    assert!(!core.section_html(&id, 1).unwrap().body.contains("class=\"item\""));
    core.apply_pdf_checks(&id).unwrap();
    assert!(core.section_html(&id, 1).unwrap().body.contains("class=\"item\""));
    check(2);

    // Read again, this time without a layout, and once more with one.
    index(serde_json::Value::Null);
    assert_eq!(core.highlight(&h.id).unwrap().text, "first chapter");
    index(first);
    check(2);
    assert!(core.section_html(&id, 1).unwrap().body.contains("class=\"item\""), "the repair is kept");

    core.add_pdf_image(&id, "1-0.png", b"png").unwrap();
    assert_eq!(core.resource(&format!("/{id}/__img/1-0.png")).unwrap().0, b"png");
    assert!(core.add_pdf_image(&id, "../x.png", b"png").is_err());
    assert!(core.resource(&format!("/{id}/__img/../../cho.db")).is_err());
    core.remove(&id).unwrap();
    assert!(core.resource(&format!("/{id}/__img/1-0.png")).is_err());
}

#[test]
fn never_serves_markup_from_books() {
    let (_dir, core, id) = setup();
    assert!(core.resource(&format!("/{id}/O/a.xhtml")).is_err());
    assert!(core.resource("/../../etc/passwd.png").is_err());
}

/// Runs against real books when they are present; they are not part of the repository.
#[test]
fn opens_the_sample_books() {
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample_books");
    let Ok(files) = std::fs::read_dir(samples) else { return };
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(dir.path(), "book://localhost").unwrap();
    for file in files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "epub")) {
        let t = std::time::Instant::now();
        let book = core.import(&file).unwrap();
        let sections = core.sections(&book.id).unwrap();
        let chapters = core.chapters(&book.id).unwrap();
        println!("\n{} / {} — {} sections, {} chars, imported in {:?}", book.title, book.author, sections.len(),
            sections.iter().map(|s| s.len).sum::<usize>(), t.elapsed());
        for c in &chapters {
            let text = core.text(&book.id, c.start, c.end).unwrap();
            println!("{}{}{} {}:{} [{}]", if c.kind == Kind::Body { "" } else { "- " }, "  ".repeat(c.depth), c.title, c.start.section, c.start.offset, text.len());
        }
        assert!(chapters.len() > 5 && !book.author.is_empty());
        assert!(!core.resource(&format!("/{}/__cover", book.id)).unwrap().0.is_empty());
        let parts = core.parts(&book.id).unwrap();
        for p in &parts {
            println!("   part {:?} {:?} ({} words)", p.kind, p.titles, p.words);
            assert!(p.kind != Kind::Body || p.words >= 800, "{} is too short", p.title);
        }
        if book.title == "Supercommunicators" {
            let last = Pos { section: sections.len() - 1, offset: usize::MAX };
            let text = core.text_with_images(&book.id, Pos { section: 0, offset: 0 }, last).unwrap();
            assert!(text.contains("[Image: THE LEARNING CONVERSATION: Rule One"));
        }
        let part = parts.iter().filter(|p| p.kind == Kind::Body).nth(3).unwrap();
        let (from, to) = (part.start, part.end);
        let sentence = core.text(&book.id, from, to).unwrap().split('.').nth(20).unwrap().to_uppercase();
        assert!(core.find_quote(&book.id, from, to, &sentence).unwrap().is_some());
        for i in 0..sections.len() {
            assert_eq!(core.section_html(&book.id, i).unwrap().len, sections[i].len);
        }
    }
}
