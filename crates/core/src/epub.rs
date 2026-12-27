//! Reads the EPUB container: metadata, reading order, table of contents and files.

use crate::render::{self, resolve};
use anyhow::{bail, Context, Result};
use roxmltree::{Document, Node, ParsingOptions};
use scraper::{ElementRef, Selector};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use zip::ZipArchive;

/// Refuse to unpack a single file larger than this; it guards against zip bombs.
const MAX_FILE: u64 = 256 * 1024 * 1024;

pub struct Epub {
    zip: ZipArchive<BufReader<File>>,
    pub title: String,
    pub author: String,
    pub language: Option<String>,
    pub cover: Option<String>,
    /// Paths of the content documents in reading order.
    pub spine: Vec<String>,
    nav: Option<String>,
    ncx: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TocLink {
    pub depth: usize,
    pub title: String,
    pub path: String,
    pub fragment: Option<String>,
}

fn xml(source: &str) -> Result<Document<'_>> {
    let options = ParsingOptions { allow_dtd: true, ..Default::default() };
    Ok(Document::parse_with_options(source, options)?)
}

fn named<'a>(root: Node<'a, 'a>, name: &'static str) -> impl Iterator<Item = Node<'a, 'a>> {
    root.descendants().filter(move |n| n.is_element() && n.tag_name().name() == name)
}

fn content(n: Node) -> String {
    let all: String = n.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect();
    crate::text::tidy(&all)
}

impl Epub {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).with_context(|| format!("Cannot open {}", path.display()))?;
        let zip = ZipArchive::new(BufReader::new(file)).context("This is not a valid EPUB file")?;
        let mut book = Epub {
            zip,
            title: String::new(),
            author: String::new(),
            language: None,
            cover: None,
            spine: vec![],
            nav: None,
            ncx: None,
        };
        book.check_drm()?;

        let container = book.read_text("META-INF/container.xml").context("This is not a valid EPUB file")?;
        let opf_path = named(xml(&container)?.root(), "rootfile")
            .find_map(|n| n.attribute("full-path").map(str::to_string))
            .context("The EPUB does not name its package file")?;
        let opf = book.read_text(&opf_path)?;
        let opf = xml(&opf).context("The EPUB package file is damaged")?;
        let root = opf.root();

        let first = |name| named(root, name).map(content).find(|s| !s.is_empty());
        book.title = first("title").unwrap_or_default();
        book.language = first("language");
        let mut authors = vec![];
        for n in named(root, "creator") {
            let name = content(n);
            if !name.is_empty() && !authors.contains(&name) {
                authors.push(name);
            }
        }
        book.author = authors.join(", ");

        struct Item {
            path: String,
            media: String,
            props: String,
        }
        let mut manifest = HashMap::new();
        for n in named(root, "item") {
            let (Some(id), Some(href)) = (n.attribute("id"), n.attribute("href")) else { continue };
            let Some((path, _)) = resolve(href, &opf_path) else { continue };
            let media = n.attribute("media-type").unwrap_or("").to_string();
            let props = n.attribute("properties").unwrap_or("").to_string();
            manifest.insert(id, Item { path, media, props });
        }
        book.spine = named(root, "itemref")
            .filter_map(|n| manifest.get(n.attribute("idref")?))
            .filter(|i| i.media.contains("html") || i.media.contains("xml"))
            .map(|i| i.path.clone())
            .collect();
        if book.spine.is_empty() {
            bail!("The EPUB has no readable content");
        }

        let has = |prop: &str| manifest.values().find(|i| i.props.split(' ').any(|p| p == prop));
        book.nav = has("nav").map(|i| i.path.clone());
        book.ncx = named(root, "spine")
            .find_map(|n| manifest.get(n.attribute("toc")?))
            .or_else(|| manifest.values().find(|i| i.media.contains("dtbncx")))
            .map(|i| i.path.clone());
        let cover_id = named(root, "meta")
            .find(|n| n.attribute("name") == Some("cover"))
            .and_then(|n| n.attribute("content"));
        book.cover = has("cover-image")
            .or_else(|| manifest.get(cover_id?))
            .filter(|i| i.media.starts_with("image/"))
            .or_else(|| {
                manifest.values().find(|i| {
                    i.media.starts_with("image/") && i.path.to_lowercase().contains("cover")
                })
            })
            .map(|i| i.path.clone());
        Ok(book)
    }

    /// Publishers may scramble fonts, which is harmless. Encrypted chapters mean DRM.
    fn check_drm(&mut self) -> Result<()> {
        let Ok(source) = self.read_text("META-INF/encryption.xml") else { return Ok(()) };
        let doc = xml(&source)?;
        let locked = named(doc.root(), "CipherReference").any(|n| {
            let uri = n.attribute("URI").unwrap_or("").to_lowercase();
            uri.ends_with("html") || uri.ends_with(".htm") || uri.ends_with(".xml")
        });
        if locked {
            bail!("This book is protected by DRM, so cho cannot open it");
        }
        Ok(())
    }

    pub fn read(&mut self, path: &str) -> Result<Vec<u8>> {
        let index = self
            .zip
            .index_for_name(path)
            .or_else(|| {
                let found = self.zip.file_names().flatten().find(|n| n.eq_ignore_ascii_case(path))?.to_string();
                self.zip.index_for_name(&found)
            })
            .with_context(|| format!("{path} is missing from the book"))?;
        let file = self.zip.by_index(index)?;
        let mut data = vec![];
        file.take(MAX_FILE + 1).read_to_end(&mut data)?;
        if data.len() as u64 > MAX_FILE {
            bail!("{path} is too large");
        }
        Ok(data)
    }

    pub fn read_text(&mut self, path: &str) -> Result<String> {
        Ok(decode(&self.read(path)?))
    }

    /// The publisher's table of contents, or an empty list if there is none.
    pub fn toc(&mut self) -> Vec<TocLink> {
        if let Some(path) = self.nav.clone() {
            if let Ok(source) = self.read_text(&path) {
                let toc = nav_toc(&source, &path);
                if !toc.is_empty() {
                    return toc;
                }
            }
        }
        if let Some(path) = self.ncx.clone() {
            if let Ok(source) = self.read_text(&path) {
                return ncx_toc(&source, &path).unwrap_or_default();
            }
        }
        vec![]
    }
}

fn nav_toc(source: &str, path: &str) -> Vec<TocLink> {
    let doc = render::parse(source);
    let navs: Vec<_> = doc.select(&Selector::parse("nav").unwrap()).collect();
    let is_toc = |n: &&ElementRef| {
        n.value().attr("epub:type").is_some_and(|t| t.split(' ').any(|t| t == "toc"))
    };
    let mut out = vec![];
    if let Some(nav) = navs.iter().find(is_toc).or(navs.first()) {
        for list in nav.child_elements().filter(|e| e.value().name() == "ol") {
            nav_list(list, 0, path, &mut out);
        }
    }
    out
}

fn nav_list(list: ElementRef, depth: usize, path: &str, out: &mut Vec<TocLink>) {
    let link = Selector::parse("a").unwrap();
    for li in list.child_elements().filter(|e| e.value().name() == "li") {
        // A heading without its own link borrows the link of its first child.
        let label = li.child_elements().find(|e| e.value().name() != "ol");
        let target = label
            .and_then(|l| if l.value().name() == "a" { Some(l) } else { l.select(&link).next() })
            .or_else(|| li.select(&link).next());
        if let (Some(label), Some(href)) = (label, target.and_then(|a| a.value().attr("href"))) {
            let title = crate::text::tidy(&label.text().collect::<String>());
            if let (false, Some((path, fragment))) = (title.is_empty(), resolve(href, path)) {
                out.push(TocLink { depth, title, path, fragment });
            }
        }
        for sub in li.child_elements().filter(|e| e.value().name() == "ol") {
            nav_list(sub, depth + 1, path, out);
        }
    }
}

fn ncx_toc(source: &str, path: &str) -> Result<Vec<TocLink>> {
    fn walk(node: Node, depth: usize, path: &str, out: &mut Vec<TocLink>) {
        for point in node.children().filter(|n| n.tag_name().name() == "navPoint") {
            let child = |name| point.children().find(move |n| n.tag_name().name() == name);
            let title = child("navLabel").map(content).unwrap_or_default();
            let target = child("content").and_then(|n| resolve(n.attribute("src")?, path));
            if let (false, Some((path, fragment))) = (title.is_empty(), target) {
                out.push(TocLink { depth, title, path, fragment });
            }
            walk(point, depth + 1, path, out);
        }
    }
    let doc = xml(source)?;
    let mut out = vec![];
    if let Some(map) = named(doc.root(), "navMap").next() {
        walk(map, 0, path, &mut out);
    }
    Ok(out)
}

/// Older books are not always UTF-8; Russian ones are often windows-1251.
fn decode(data: &[u8]) -> String {
    if let Some((encoding, _)) = encoding_rs::Encoding::for_bom(data) {
        return encoding.decode(data).0.into_owned();
    }
    let head = String::from_utf8_lossy(&data[..data.len().min(1024)]).to_lowercase();
    let declared = ["encoding=", "charset="].iter().find_map(|key| {
        let rest = head.split(key).nth(1)?.trim_start_matches(['"', '\'']);
        let name: String =
            rest.chars().take_while(|c| c.is_ascii_alphanumeric() || "-_".contains(*c)).collect();
        encoding_rs::Encoding::for_label(name.as_bytes())
    });
    declared.unwrap_or(encoding_rs::UTF_8).decode_without_bom_handling(data).0.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_declared_encodings() {
        let mut data = b"<?xml version=\"1.0\" encoding=\"windows-1251\"?><p>".to_vec();
        data.extend([0xCF, 0xF0, 0xE8, 0xE2, 0xE5, 0xF2]);
        assert!(decode(&data).ends_with("Привет"));
    }

    #[test]
    fn reads_nested_nav() {
        let toc = nav_toc(
            r##"<nav epub:type="landmarks"><ol><li><a href="x">no</a></li></ol></nav>
            <nav epub:type="toc"><ol><li><span>Part</span><ol><li><a href="c.html#s">One</a></li></ol></li></ol></nav>"##,
            "t/nav.html",
        );
        let titles: Vec<_> = toc.iter().map(|t| (t.depth, t.title.as_str(), t.path.as_str())).collect();
        assert_eq!(titles, [(0, "Part", "t/c.html"), (1, "One", "t/c.html")]);
    }
}
