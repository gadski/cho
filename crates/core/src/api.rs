//! One entry point for the web view. The Tauri app and the dev bridge both call [`call`].

use crate::store::{chapter_at, Core, PdfInput, Scope};
use crate::text::Pos;
use anyhow::{bail, Context, Result};
use base64::Engine;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::path::Path;

fn arg<T: DeserializeOwned>(params: &Value, name: &str) -> Result<T> {
    serde_json::from_value(params[name].clone()).with_context(|| format!("Bad value for {name}"))
}

fn base64_arg(params: &Value, name: &str) -> Result<Option<Vec<u8>>> {
    let data: Option<String> = arg(params, name)?;
    Ok(data.map(|d| base64::engine::general_purpose::STANDARD.decode(d)).transpose()?)
}

pub fn call(core: &Core, method: &str, p: Value) -> Result<Value> {
    let book = || arg::<String>(&p, "book");
    Ok(match method {
        "library.list" => json!(core.books()?),
        "library.import" => json!(core.import(Path::new(&arg::<String>(&p, "path")?))?),
        "library.chapter" => json!(core.chapter_left(&book()?)?),
        "library.remove" => json!(core.remove(&book()?)?),

        "book.open" => {
            let id = book()?;
            core.touch(&id)?;
            if let Err(e) = core.apply_pdf_checks(&id) {
                eprintln!("Repaired pages could not be put into the book: {e:?}"); // It opens without them.
            }
            json!({
                "book": core.book(&id)?,
                "sections": core.sections(&id)?,
                "chapters": core.chapters(&id)?,
                "position": core.position(&id)?,
                "highlights": core.highlights(Some(&id), "")?,
                "pages": core.pdf_starts(&id)?,
            })
        }
        "book.section" => {
            let r = core.section_html(&book()?, arg(&p, "section")?)?;
            json!({
                "html": r.body, "len": r.len, "stylesheets": r.stylesheets, "styles": r.styles,
                "bodyClass": r.body_class, "lang": r.lang, "dir": r.dir,
            })
        }
        "book.link" => json!(core.resolve_link(&book()?, arg(&p, "section")?, &arg::<String>(&p, "href")?)?),
        "book.search" => {
            let scope = arg::<Option<Scope>>(&p, "scope")?.unwrap_or_default();
            json!(core.search(&book()?, &arg::<String>(&p, "query")?, scope, 300)?)
        }
        "book.parts" => json!(core.parts(&book()?)?),
        "book.text" => json!(core.text_with_images(&book()?, arg(&p, "from")?, arg(&p, "to")?)?),
        "book.quote" => {
            let quote: String = arg(&p, "quote")?;
            let found = core.find_quote(&book()?, arg(&p, "from")?, arg(&p, "to")?, &quote)?;
            json!(found.map(|(section, start, end)| json!({ "section": section, "start": start, "end": end })))
        }
        "pdf.page" => json!(core.pdf_page(&book()?, arg(&p, "page")?)?),
        "pdf.where" => {
            let pos = Pos { section: arg(&p, "section")?, offset: arg(&p, "offset")? };
            json!(core.pdf_where(&book()?, pos)?)
        }
        "pdf.doubts" => json!({ "pages": core.pdf_doubts(&book()?)?, "total": core.pdf_length(&book()?)? }),
        "pdf.image" => json!(core.add_pdf_image(&book()?, &arg::<String>(&p, "name")?, &base64_arg(&p, "data")?.context("No data")?)?),
        "pdf.index" => {
            let input: PdfInput = serde_json::from_value(p.clone()).context("Bad PDF text")?;
            json!(core.index_pdf(&book()?, input, base64_arg(&p, "cover")?)?)
        }

        "reading.position" => {
            let pos = Pos { section: arg(&p, "section")?, offset: arg(&p, "offset")? };
            json!(core.set_position(&book()?, pos)?)
        }
        "reading.record" => json!(core.record_reading(
            &book()?, arg(&p, "section")?, arg(&p, "start")?, arg(&p, "end")?, arg(&p, "ms")?,
        )?),
        "reading.mark" => {
            let pos = Pos { section: arg(&p, "section")?, offset: arg(&p, "offset")? };
            json!(core.mark_read(&book()?, pos)?)
        }
        "reading.context" => reading_context(core, &book()?)?,

        "highlights.list" => {
            let id: Option<String> = arg(&p, "book")?;
            json!(core.highlights(id.as_deref(), &arg::<Option<String>>(&p, "query")?.unwrap_or_default())?)
        }
        "highlights.add" => json!(core.add_highlight(
            &book()?, arg(&p, "section")?, arg(&p, "start")?, arg(&p, "end")?,
            arg::<Option<String>>(&p, "color")?.as_deref().unwrap_or("yellow"), &arg::<Option<String>>(&p, "note")?.unwrap_or_default(),
        )?),
        "highlights.update" => {
            let color: Option<String> = arg(&p, "color")?;
            let note: Option<String> = arg(&p, "note")?;
            json!(core.update_highlight(&arg::<String>(&p, "id")?, color.as_deref(), note.as_deref())?)
        }
        "highlights.markdown" => json!(core.highlights_markdown(arg::<Option<String>>(&p, "book")?.as_deref())?),
        "highlights.delete" => json!(core.delete_highlight(&arg::<String>(&p, "id")?)?),

        "settings.get" => json!(core.setting(&arg::<String>(&p, "key")?)?),
        "settings.set" => json!(core.set_setting(&arg::<String>(&p, "key")?, &p["value"])?),
        _ => bail!("Unknown method {method}"),
    })
}

/// What an assistant needs to know about where the reader is, without any book text.
/// Fetch text with `book.text`, and stay at or before `position` to avoid spoilers.
pub fn reading_context(core: &Core, id: &str) -> Result<Value> {
    let position = core.position(id)?.unwrap_or(Pos { section: 0, offset: 0 });
    let chapters = core.chapters(id)?;
    let current = chapter_at(&chapters, position).map(|c| c.index);
    let mut list = vec![];
    for c in &chapters {
        let mut v = json!(c);
        v["read"] = json!(core.read_share(id, c.start, c.end)?);
        list.push(v);
    }
    Ok(json!({
        "book": core.book(id)?,
        "position": position,
        "currentChapter": current,
        "chapters": list,
        "readRanges": core.read_ranges(id)?,
    }))
}
