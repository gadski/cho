//! Turns one EPUB content document into safe HTML plus its canonical text.
//!
//! The canonical text of a section is the concatenation of every text node in the HTML this
//! module emits. The web view walks the same text nodes, so both sides share offsets. To keep
//! words of neighbouring blocks apart, a newline is written after each block element.

use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, CONTROLS};
use regex::{Captures, Regex};
use scraper::{node::Element, ElementRef, Html, Node};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Bump when the emitted text changes, so stored books are indexed again and highlights moved.
pub const TEXT_VERSION: i64 = 1;

#[derive(Debug, Default)]
pub struct Rendered {
    pub body: String,
    pub text: String,
    pub len: usize,
    pub stylesheets: Vec<String>,
    pub styles: Vec<String>,
    pub body_class: String,
    pub lang: Option<String>,
    pub dir: Option<String>,
    /// Element id to text offset, for table of contents entries and links.
    pub ids: HashMap<String, usize>,
    pub heading: Option<String>,
    /// Alternative text of images and the offset where each one stands. It is kept apart from
    /// `text`, because the web view does not see it and offsets must match.
    pub images: Vec<(usize, String)>,
}

const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];
/// Dropped with everything inside them.
const DROP: &[&str] = &[
    "script", "noscript", "iframe", "object", "embed", "applet", "base", "meta", "link", "title",
    "head", "template", "audio", "video", "input", "button", "select", "textarea", "frameset",
    "foreignObject", "animate", "set", "animateTransform", "animateMotion",
];
/// Dropped, but their children stay.
const UNWRAP: &[&str] = &["html", "body", "form"];
const BLOCK: &[&str] = &[
    "address", "article", "aside", "blockquote", "br", "caption", "dd", "div", "dl", "dt",
    "figcaption", "figure", "footer", "h1", "h2", "h3", "h4", "h5", "h6", "header", "hr", "li",
    "main", "nav", "ol", "p", "pre", "section", "table", "td", "th", "tr", "ul",
];

/// XHTML allows `<a id="x"/>`; an HTML parser reads that as an unclosed tag.
static SELF_CLOSED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<([A-Za-z][\w:.-]*)((?:\s+[^\s"'<>/=]+(?:\s*=\s*(?:"[^"]*"|'[^']*'))?)*)\s*/>"#)
        .unwrap()
});

pub fn parse(source: &str) -> Html {
    let fixed = SELF_CLOSED.replace_all(source, |c: &Captures| {
        if VOID.contains(&c[1].to_ascii_lowercase().as_str()) {
            c[0].to_string()
        } else {
            format!("<{}{}></{}>", &c[1], &c[2], &c[1])
        }
    });
    Html::parse_document(&fixed)
}

/// `path` is the document's path inside the EPUB; `base` is the URL its resources are served from.
pub fn render(source: &str, path: &str, base: &str) -> Rendered {
    let doc = parse(source);
    let mut out = Rendered::default();
    for node in doc.tree.nodes() {
        let Some(el) = ElementRef::wrap(node) else { continue };
        let e = el.value();
        match e.name() {
            "html" => {
                out.lang = e.attr("lang").or(e.attr("xml:lang")).map(str::to_string);
                out.dir = e.attr("dir").map(str::to_string);
            }
            "body" => {
                out.body_class = e.attr("class").unwrap_or("").to_string();
                out.lang = e.attr("lang").or(e.attr("xml:lang")).map(str::to_string).or(out.lang);
                out.dir = e.attr("dir").map(str::to_string).or(out.dir);
                if let Some(id) = e.id() {
                    out.ids.insert(id.to_string(), 0);
                }
            }
            "link" => {
                let rel = e.attr("rel").unwrap_or("").to_ascii_lowercase();
                if rel.contains("stylesheet") && !rel.contains("alternate") {
                    if let Some(url) = e.attr("href").and_then(|h| resource_url(h, path, base)) {
                        out.stylesheets.push(url);
                    }
                }
            }
            "style" => out.styles.push(el.text().collect::<String>().replace("</", "<\\/")),
            "h1" | "h2" | "h3" if out.heading.is_none() => {
                let t = crate::text::tidy(&heading(*el));
                if !t.is_empty() {
                    out.heading = Some(t);
                }
            }
            _ => {}
        }
    }
    let mut w = Writer { out, path, base };
    w.children(*doc.root_element(), false);
    w.out
}

/// Text of a heading. Line breaks separate words; drop caps and small caps do not.
fn heading(node: NodeRef) -> String {
    node.descendants()
        .map(|n| match n.value() {
            Node::Text(t) => t.to_string(),
            Node::Element(e) if e.name() == "br" => " ".to_string(),
            _ => String::new(),
        })
        .collect()
}

struct Writer<'a> {
    out: Rendered,
    path: &'a str,
    base: &'a str,
}

type NodeRef<'a> = ego_tree::NodeRef<'a, Node>;

impl Writer<'_> {
    fn children(&mut self, node: NodeRef, pre: bool) {
        for child in node.children() {
            match child.value() {
                Node::Text(t) => self.text(t),
                Node::Element(e) => self.element(child, e, pre),
                _ => {}
            }
        }
    }

    fn text(&mut self, t: &str) {
        // The browser's parser drops NULs and turns CR into LF.
        let t = t.replace('\0', "").replace("\r\n", "\n").replace('\r', "\n");
        self.out.len += crate::text::len16(&t);
        self.out.text.push_str(&t);
        escape(&t, false, &mut self.out.body);
    }

    fn element(&mut self, node: NodeRef, e: &Element, pre: bool) {
        let name = e.name();
        if DROP.contains(&name) || name == "style" {
            return;
        }
        if UNWRAP.contains(&name) {
            return self.children(node, pre);
        }
        if let Some(id) = e.id().or(if name == "a" { e.attr("name") } else { None }) {
            self.out.ids.entry(id.to_string()).or_insert(self.out.len);
        }
        if let ("img" | "image", Some(alt)) = (name, e.attr("alt")) {
            let alt = crate::text::tidy(alt);
            if !alt.is_empty() {
                self.out.images.push((self.out.len, alt));
            }
        }
        self.out.body.push('<');
        self.out.body.push_str(name);
        self.attrs(e);
        self.out.body.push('>');
        let pre = pre || name == "pre";
        if !VOID.contains(&name) {
            if name == "pre" {
                // The parser swallows one newline right after <pre>.
                self.out.body.push('\n');
            }
            self.children(node, pre);
            self.out.body.push_str("</");
            self.out.body.push_str(name);
            self.out.body.push('>');
        }
        // Inside <pre> a newline would show, so only the text's own line breaks count there.
        let inside_pre = pre && name != "pre";
        if BLOCK.contains(&name) && !inside_pre {
            self.text(if matches!(name, "td" | "th") { "\t" } else { "\n" });
        }
    }

    fn attrs(&mut self, e: &Element) {
        let link = e.name() == "a";
        if link && e.attr("href").is_some() {
            self.out.body.push_str(" href=\"#\"");
        }
        for (key, value) in e.attrs() {
            let lower = key.to_ascii_lowercase();
            let (key, value) = match lower.as_str() {
                k if k.starts_with("on") => continue,
                "srcdoc" | "srcset" | "action" | "formaction" | "ping" | "target" | "background"
                | "contenteditable" | "autofocus" | "tabindex" => continue,
                // The reader handles clicks itself.
                "href" | "xlink:href" if link => ("data-href", value.to_string()),
                "src" | "href" | "xlink:href" | "poster" => {
                    if value.starts_with('#') {
                        (key, value.to_string())
                    } else if let Some(url) = resource_url(value, self.path, self.base) {
                        (key, url)
                    } else {
                        continue;
                    }
                }
                _ => (key, value.to_string()),
            };
            if key.chars().any(|c| c.is_whitespace() || "\"'<>/=".contains(c)) {
                continue;
            }
            // xlink:href arrives as plain "href" for SVG elements, which browsers accept.
            self.out.body.push(' ');
            self.out.body.push_str(key);
            self.out.body.push_str("=\"");
            escape(&value, true, &mut self.out.body);
            self.out.body.push('"');
        }
    }
}

/// The paragraph, list item or the like around a place, read from the HTML that this file and
/// `layout.rs` write. Offsets are those of the text in it.
pub fn block_around(body: &str, offset: usize) -> (usize, usize) {
    let (mut start, mut at, mut rest) = (0, 0, body);
    while let Some(c) = rest.chars().next() {
        if c == '<' {
            let Some(close) = rest.find('>') else { break };
            let name = rest[1..close].trim_start_matches('/').split_whitespace().next().unwrap_or("");
            if BLOCK.contains(&name) && name != "br" {
                if at > offset {
                    return (start, at);
                }
                start = at;
            }
            // The parser swallows one newline right after <pre>.
            let skip = usize::from(name == "pre" && !rest.starts_with("</") && rest[close + 1..].starts_with('\n'));
            rest = &rest[close + 1 + skip..];
        } else {
            let len = if c == '&' { rest.find(';').map_or(1, |end| end + 1) } else { c.len_utf8() };
            at += c.len_utf16();
            rest = &rest[len..];
        }
    }
    (start, at.max(start))
}

pub fn escape(s: &str, attr: bool, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\u{a0}' => out.push_str("&nbsp;"),
            '"' if attr => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

const PATH: &AsciiSet = &CONTROLS
    .add(b' ').add(b'"').add(b'#').add(b'%').add(b'<').add(b'>').add(b'?').add(b'`')
    .add(b'{').add(b'}').add(b'\'').add(b'\\').add(b'^').add(b'|').add(b'[').add(b']');

fn resource_url(href: &str, from: &str, base: &str) -> Option<String> {
    if href.trim_start().get(..11).is_some_and(|p| p.eq_ignore_ascii_case("data:image/")) {
        return Some(href.trim().to_string());
    }
    let (path, _) = resolve(href, from)?;
    Some(format!("{base}/{}", utf8_percent_encode(&path, PATH)))
}

/// Resolves a relative link inside the EPUB to `(path, fragment)`. External links give `None`.
pub fn resolve(href: &str, from: &str) -> Option<(String, Option<String>)> {
    let href = href.trim();
    let scheme = href.find(':').is_some_and(|colon| {
        href[..colon].chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    });
    if scheme || href.starts_with("//") {
        return None;
    }
    let decode = |s: &str| percent_decode_str(s).decode_utf8_lossy().into_owned();
    let (path, fragment) = match href.split_once('#') {
        Some((p, f)) => (p, Some(decode(f))),
        None => (href, None),
    };
    let path = decode(path.split('?').next().unwrap_or(""));
    if path.is_empty() {
        return Some((from.to_string(), fragment));
    }
    let mut parts: Vec<&str> = match from.rsplit_once('/') {
        Some((dir, _)) if !path.starts_with('/') => dir.split('/').collect(),
        _ => vec![],
    };
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    Some((parts.join("/"), fragment))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(body: &str) -> Rendered {
        render(&format!("<html xml:lang=\"en\"><head><title/></head><body class=\"c\">{body}</body></html>"), "a/b/ch.xhtml", "book://x")
    }

    #[test]
    fn strips_active_content() {
        let out = r(r#"<p onclick="x()">Hi<script>evil()</script></p><iframe src="x"></iframe><a href="javascript:x()">l</a><img src="http://e.com/t.png"/>"#);
        assert_eq!(out.text, "Hi\nl");
        for bad in ["onclick", "script>", "iframe", "e.com"] {
            assert!(!out.body.contains(bad), "{bad} in {}", out.body);
        }
        assert!(out.body.contains("data-href=\"javascript:x()\""));
    }

    #[test]
    fn finds_the_block_around_a_place() {
        let out = r("<h1>One</h1>\n<div><p title=\"a > b\">Two &amp; <i>three</i>\nfour&#160;😀<br/>five</p><pre>\nsix\nseven</pre></div>");
        let around = |word: &str| {
            let at = crate::text::len16(&out.text[..out.text.find(word).unwrap()]);
            let (a, b) = block_around(&out.body, at);
            crate::text::slice16(&out.text, a, b).trim().to_string()
        };
        assert_eq!(around("One"), "One");
        assert_eq!(around("three"), "Two & three\nfour\u{a0}😀\nfive");
        assert_eq!(around("five"), around("Two"));
        assert_eq!(around("seven"), "six\nseven");
    }

    #[test]
    fn separates_blocks_and_records_ids() {
        let out = r(r#"<h1>One</h1><p>a<a id="t"/>b</p><p id="u">c</p>"#);
        assert_eq!(out.text, "One\nab\nc\n");
        assert_eq!(out.ids["t"], 5);
        assert_eq!(out.ids["u"], 7);
        assert_eq!(out.heading.as_deref(), Some("One"));
        assert_eq!(out.lang.as_deref(), Some("en"));
        assert_eq!(out.body_class, "c");
    }

    #[test]
    fn keeps_words_with_drop_caps_whole() {
        let out = r(r#"<h1>C<small>ONTENTS</small><br/>two</h1><p><span class="dropcap">W</span>hen</p>"#);
        assert_eq!(out.text, "CONTENTS\ntwo\nWhen\n");
        assert_eq!(out.heading.as_deref(), Some("CONTENTS two"));
    }

    #[test]
    fn keeps_code_blocks_as_written() {
        let out = r("<pre>\n\nfn a() {\n  <div>x</div>}</pre>");
        assert_eq!(out.text, "\nfn a() {\n  x}\n");
        assert!(out.body.starts_with("<pre>\n\nfn"));
    }

    #[test]
    fn keeps_tables_and_image_text() {
        let out = r(r#"<table><tr><th>a</th><th>b</th></tr><tr><td>1</td><td>2</td></tr></table><p>x<img alt=" Rule
one " src="i.png"/></p>"#);
        assert!(out.text.starts_with("a\tb\t\n1\t2\t\n"), "{:?}", out.text);
        assert_eq!(out.images, [(out.text.find('x').unwrap() + 1, "Rule one".to_string())]);
    }

    #[test]
    fn resolves_links() {
        assert_eq!(resolve("../img/a%20b.png", "a/b/c.html").unwrap().0, "a/img/a b.png");
        assert_eq!(resolve("#n1", "a/c.html").unwrap(), ("a/c.html".into(), Some("n1".into())));
        assert_eq!(resolve("/x.html", "a/c.html").unwrap().0, "x.html");
        assert!(resolve("https://a.b/", "c").is_none());
        assert!(r(r#"<img src="../i/x y.png">"#).body.contains("book://x/a/i/x%20y.png"));
    }
}
