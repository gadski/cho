//! What a dictionary says about a word: the ones that come with macOS and are switched on in its
//! Dictionary app. The meanings are looked up on the Mac each time, and never stored.
//!
//! macOS has one public call for this, which gives a single entry as one line of text. The calls
//! that give every entry with its structure are private. They are found while cho runs, so a macOS
//! without them costs the meanings and nothing else.

use cho_core::render;
use cho_core::text::tidy;
use scraper::{ElementRef, Selector};
use serde::Serialize;
use std::sync::LazyLock;

/// More senses than this help nobody in the margin of a book.
const MOST_SENSES: usize = 20;

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Meaning {
    /// The name of the dictionary, or nothing if no dictionary has the word.
    pub source: Option<String>,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub headword: String,
    /// As the dictionary prints it: between slashes if it is IPA, or in its own respelling.
    pub pronunciation: Option<String>,
    pub groups: Vec<Group>,
}

/// The senses of one part of speech.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Group {
    /// Such as "noun, derogatory".
    pub part: String,
    pub senses: Vec<String>,
}

/// One dictionary's records for a word.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub name: String,
    /// The languages it covers. Empty if macOS does not say.
    pub languages: Vec<String>,
    pub records: Vec<String>,
}

/// Looks a word or phrase up. `book_language` is what the book says about itself.
pub fn define(word: &str, book_language: Option<&str>) -> Meaning {
    // A phrase can stand under one of its words, as "take off" does under "take".
    let parts: Vec<&str> = word.split_whitespace().collect();
    let parts = if parts.len() > 1 { parts } else { vec![] };
    let parts: Vec<_> = parts.into_iter().map(|part| (part, look_up(part))).collect();
    choose(word, &language_of(word, book_language), &look_up(word), &parts)
}

fn choose(word: &str, language: &str, whole: &[Found], parts: &[(&str, Vec<Found>)]) -> Meaning {
    let ours = |found: &&Found| found.languages.is_empty() || found.languages.iter().any(|l| primary(l) == primary(language));
    let look = |all: &[Found], inside: Option<&str>| -> Vec<(String, Vec<Read>)> {
        let read_all = |f: &Found| f.records.iter().filter_map(|r| read(r, word, inside)).collect::<Vec<_>>();
        all.iter().filter(ours).map(|f| (f.name.clone(), read_all(f))).filter(|(_, read)| !read.is_empty()).collect()
    };
    let found: Vec<_> = look(whole, None).into_iter().chain(parts.iter().flat_map(|(part, all)| look(all, Some(part)))).collect();
    // A dictionary that explains comes before one that only translates: cho translates as well.
    let explains = |(_, read): &&(String, Vec<Read>)| read.iter().any(|r| r.explains);
    let Some((name, best)) = found.iter().find(explains).or(found.first()) else { return Meaning::default() };
    let mut entries = merge(best.iter().map(|r| r.entry.clone()).collect());
    // Another dictionary may give the pronunciation in IPA, which more readers can read.
    let ipa = |e: &Entry| e.pronunciation.clone().filter(|p| p.starts_with('/'));
    for e in &mut entries {
        let others = found.iter().flat_map(|(_, read)| read).map(|r| &r.entry);
        if let Some(better) = ipa(e).or(others.filter(|o| o.headword == e.headword).find_map(ipa)) {
            e.pronunciation = Some(better);
        }
    }
    Meaning { source: Some(name.clone()), entries }
}

fn primary(language: &str) -> &str {
    language.split(['-', '_']).next().unwrap_or_default()
}

/// The language of a word. Its letters decide where they can, because books quote other languages.
pub fn language_of(word: &str, book: Option<&str>) -> String {
    let book = book.map(str::trim).filter(|b| primary(b).len() == 2 && b.is_ascii());
    let written = |from: &[&str]| book.filter(|b| from.contains(&primary(b).to_ascii_lowercase().as_str()));
    let has = |range: std::ops::RangeInclusive<char>| word.chars().any(|c| range.contains(&c));
    const CYRILLIC: &[&str] = &["ru", "uk", "be", "bg", "sr", "mk", "kk", "ky", "mn", "tg"];
    const OTHERS: &[&str] = &["el", "he", "ar", "fa", "ur", "hi", "zh", "ja", "ko", "th", "ka", "hy"];
    if has('\u{400}'..='\u{52f}') {
        return written(CYRILLIC).unwrap_or("ru").into();
    }
    if word.chars().any(|c| c.is_ascii_alphabetic()) && (written(CYRILLIC).is_some() || written(OTHERS).is_some()) {
        return "en".into();
    }
    if has('\u{3040}'..='\u{30ff}') {
        return "ja".into();
    }
    book.unwrap_or("en").into()
}

struct Read {
    entry: Entry,
    /// Whether it says what the word means, and not only how it is translated.
    explains: bool,
}

macro_rules! selector {
    ($name:ident, $css:literal) => {
        static $name: LazyLock<Selector> = LazyLock::new(|| Selector::parse($css).unwrap());
    };
}
selector!(HEADWORD, ".hw");
// Inflections and derived words have sounds of their own further down.
selector!(SOUND, ".hg > .prx .ph, .hwg > .prx .ph");
selector!(GROUP, ".se1, .gramb");
selector!(PART, ".pos, .ps");
// Verbs in the Russian dictionary have an aspect instead of a part of speech.
selector!(GRAMMAR, ".se1 > .x_xdh > .gg");
selector!(LABEL, ".se1 > .x_xdh > .lg");
selector!(EXPLAINED, ".msDict.t_core, .msDict.t_first");
selector!(TRANSLATED, ".semb");
selector!(TRANSLATION, ".trans");
selector!(HINT, ".ind");
selector!(SUB_ENTRY, ".subEntry");
selector!(PHRASE, ".l");

/// Text of an element, without the parts that only printing needs.
fn text(el: ElementRef) -> String {
    tidy(&el.text().collect::<String>()).trim_matches([' ', ':', ',', ';']).to_string()
}

/// Whether an element stands inside one with this class, below `top`.
fn within(el: ElementRef, class: &str, top: ElementRef) -> bool {
    el.ancestors().take_while(|a| a.id() != top.id()).filter_map(ElementRef::wrap).any(|a| a.value().classes().any(|c| c == class))
}

fn child<'a>(el: ElementRef<'a>, class: &str) -> Option<ElementRef<'a>> {
    el.child_elements().find(|c| c.value().classes().any(|x| x == class))
}

/// Reads one record. With `inside`, a word of the phrase, it is looked for among the phrases of the entry.
fn read(html: &str, word: &str, inside: Option<&str>) -> Option<Read> {
    let doc = render::parse(html);
    let root = doc.root_element();
    // The number of a homograph and the dots between syllables are no part of the word.
    let head = root.select(&HEADWORD).next()?;
    let headword: String = text(head).trim_start_matches(|c: char| c.is_ascii_digit()).trim_end_matches(|c: char| c.is_ascii_digit()).trim().into();
    let same = |a: &str, b: &str| {
        let plain = |s: &str| s.to_lowercase().replace(['\u{301}', '\u{ad}'], "").replace(['-', '’'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
        plain(a) == plain(b)
    };
    let (top, headword, pronunciation) = if let Some(part) = inside {
        // "took off" is under "take", as "take off".
        let basic: Vec<&str> = word.split_whitespace().map(|w| if w == part { headword.as_str() } else { w }).collect();
        let wanted = [word.to_string(), basic.join(" ")];
        let of = |el: &ElementRef| el.select(&PHRASE).next().map(text).filter(|l| wanted.iter().any(|w| same(l, w)));
        let (el, phrase) = root.select(&SUB_ENTRY).find_map(|el| Some((el, of(&el)?)))?;
        (el, phrase, None)
    } else {
        // The dictionary answers "take off" with "takeoff", which is something else.
        if word.contains(char::is_whitespace) && !same(&headword, word) {
            return None;
        }
        (root, headword, sound(root))
    };

    let mut explains = false;
    let mut groups: Vec<Group> = vec![];
    let mut parts: Vec<ElementRef> = top.select(&GROUP).filter(|g| inside.is_some() || !within(*g, "subEntryBlock", top)).collect();
    if parts.is_empty() {
        parts.push(top);
    }
    for group in parts {
        let mut senses = vec![];
        for sense in group.select(&EXPLAINED).filter(|s| inside.is_some() || !within(*s, "subEntryBlock", top)) {
            if let Some(d) = child(sense, "df").map(text).filter(|d| !d.is_empty()) {
                explains = true;
                // Beside the definition, or in the Russian dictionary one level up.
                let label = child(sense, "lg").or(sense.parent().and_then(ElementRef::wrap).filter(|p| !p.value().classes().any(|c| c == "se1")).and_then(|p| child(p, "lg")));
                senses.push(match label.map(text).filter(|l| !l.is_empty()) {
                    Some(l) => format!("({l}) {d}"),
                    None => d,
                });
            }
        }
        if senses.is_empty() {
            for sense in group.select(&TRANSLATED) {
                // Not the translations of its examples.
                let all: Vec<String> = sense.select(&TRANSLATION).filter(|t| !within(*t, "exg", sense)).map(text).filter(|t| !t.is_empty()).collect();
                let hint = sense.select(&HINT).find(|h| !within(*h, "exg", sense)).map(text).filter(|h| !h.is_empty());
                if !all.is_empty() {
                    senses.push(match hint {
                        Some(h) => format!("({}) {}", h.trim_matches(['(', ')']), all.join(", ")),
                        None => all.join(", "),
                    });
                }
            }
        }
        if senses.is_empty() {
            continue;
        }
        senses.truncate(MOST_SENSES);
        let part = group.select(&PART).next().or(group.select(&GRAMMAR).next()).map(text);
        let label = group.select(&LABEL).next().map(text);
        let part = [part, label].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        groups.push(Group { part, senses });
    }
    (!groups.is_empty()).then_some(Read { entry: Entry { headword, pronunciation, groups }, explains })
}

/// The pronunciation, American if there are several, because the voice of the Mac is too.
fn sound(root: ElementRef) -> Option<String> {
    let all: Vec<ElementRef> = root.select(&SOUND).collect();
    let american = |el: &&ElementRef| el.value().attr("dialect") == Some("AmE");
    let respelled = |el: &&ElementRef| el.value().classes().any(|c| c == "t_respell");
    let ipa: Vec<ElementRef> = all.iter().copied().filter(|el| !respelled(&el)).collect();
    if let Some(el) = ipa.iter().find(american).or(ipa.first()) {
        return Some(format!("/{}/", text(*el).trim_matches(['/', '|', ' ', '[', ']'])));
    }
    all.first().map(|el| text(*el).trim_matches(['|', ' ']).to_string()).filter(|s| !s.is_empty())
}

/// Puts homographs, such as the two words "bank", under one headword if they sound the same.
fn merge(entries: Vec<Entry>) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    for e in entries {
        match out.iter_mut().find(|o| o.headword == e.headword && (o.pronunciation == e.pronunciation || e.pronunciation.is_none())) {
            Some(same) => same.groups.extend(e.groups),
            None => out.push(e),
        }
    }
    out
}

#[cfg(not(target_os = "macos"))]
fn look_up(_: &str) -> Vec<Found> {
    vec![]
}

#[cfg(target_os = "macos")]
use mac::look_up;

#[cfg(target_os = "macos")]
mod mac {
    use super::Found;
    use crate::provider::lock;
    use core_foundation::array::{CFArray, CFArrayRef};
    use core_foundation::base::{CFType, CFTypeRef, TCFType};
    use core_foundation::dictionary::CFDictionary;
    use core_foundation::string::{CFString, CFStringRef};
    use std::ffi::{c_char, c_int, c_long, c_void, CStr};
    use std::ptr::null;
    use std::sync::{Mutex, OnceLock};

    extern "C" {
        fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    const RTLD_LAZY: c_int = 1;
    const CORE_SERVICES: &CStr = c"/System/Library/Frameworks/CoreServices.framework/CoreServices";

    type Get = unsafe extern "C" fn(CFTypeRef) -> CFTypeRef;

    struct Calls {
        active: unsafe extern "C" fn() -> CFArrayRef,
        identifier: Get,
        name: Get,
        languages: Option<Get>,
        records: unsafe extern "C" fn(CFTypeRef, CFStringRef, *const c_void, *const c_void) -> CFArrayRef,
        data: unsafe extern "C" fn(CFTypeRef, c_long) -> CFStringRef,
    }

    /// None on a macOS that lacks one of the calls.
    fn calls() -> Option<&'static Mutex<Calls>> {
        static CALLS: OnceLock<Option<Mutex<Calls>>> = OnceLock::new();
        // SAFETY: the names belong to functions of these types, as tried on macOS 26.
        CALLS.get_or_init(|| unsafe {
            let lib = dlopen(CORE_SERVICES.as_ptr(), RTLD_LAZY);
            if lib.is_null() {
                return None;
            }
            let find = |name: &CStr| Some(dlsym(lib, name.as_ptr())).filter(|f| !f.is_null());
            type Records = unsafe extern "C" fn(CFTypeRef, CFStringRef, *const c_void, *const c_void) -> CFArrayRef;
            Some(Mutex::new(Calls {
                active: std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> CFArrayRef>(find(c"DCSGetActiveDictionaries")?),
                identifier: std::mem::transmute::<*mut c_void, Get>(find(c"DCSDictionaryGetIdentifier")?),
                name: std::mem::transmute::<*mut c_void, Get>(find(c"DCSDictionaryGetName")?),
                languages: find(c"DCSDictionaryGetLanguages").map(|f| std::mem::transmute::<*mut c_void, Get>(f)),
                records: std::mem::transmute::<*mut c_void, Records>(find(c"DCSCopyRecordsForSearchString")?),
                data: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(CFTypeRef, c_long) -> CFStringRef>(find(c"DCSRecordCopyData")?),
            }))
        }).as_ref()
    }

    /// Text that belongs to someone else, if it is text at all.
    unsafe fn string(v: CFTypeRef) -> Option<String> {
        (!v.is_null()).then(|| CFType::wrap_under_get_rule(v))?.downcast::<CFString>().map(|s| s.to_string())
    }

    /// Every active dictionary that has the word, in the order the reader gave them.
    pub fn look_up(word: &str) -> Vec<Found> {
        let Some(calls) = calls() else { return vec![] };
        // One at a time: nothing says that these calls can stand two.
        let calls = lock(calls);
        let word = CFString::new(word);
        let mut out = vec![];
        // SAFETY: "Get" lends and "Copy" gives, and every result may be null.
        unsafe {
            let active = (calls.active)();
            if active.is_null() {
                return out;
            }
            for dictionary in CFArray::<CFType>::wrap_under_get_rule(active).iter() {
                let dictionary = dictionary.as_CFTypeRef();
                let id = string((calls.identifier)(dictionary)).unwrap_or_default();
                // Two thesauruses and two that answer with names of products and people.
                if ["OAWT", "OTE", "AppleDictionary", "Wikipedia"].iter().any(|no| id.ends_with(&format!(".{no}"))) {
                    continue;
                }
                let records = (calls.records)(dictionary, word.as_concrete_TypeRef(), null(), null());
                if records.is_null() {
                    continue;
                }
                let records = CFArray::<CFType>::wrap_under_create_rule(records);
                let records = records.iter().filter_map(|r| {
                    let data = (calls.data)(r.as_CFTypeRef(), 0);
                    (!data.is_null()).then(|| CFString::wrap_under_create_rule(data).to_string())
                });
                out.push(Found {
                    name: string((calls.name)(dictionary)).unwrap_or_default(),
                    languages: calls.languages.map(|get| languages(get(dictionary))).unwrap_or_default(),
                    records: records.collect(),
                });
            }
        }
        out
    }

    /// The languages whose words can be looked up. They come as a list of dictionaries.
    unsafe fn languages(v: CFTypeRef) -> Vec<String> {
        let list = (!v.is_null()).then(|| CFType::wrap_under_get_rule(v)).and_then(|v| v.downcast::<CFArray>());
        let key = CFString::from_static_string("DCSDictionaryIndexLanguage");
        let one = |item: CFTypeRef| {
            let item = CFType::wrap_under_get_rule(item).downcast::<CFDictionary>()?;
            string(*item.find(key.as_CFTypeRef())?)
        };
        list.map(|l| l.iter().filter_map(|item| one(*item)).collect()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The markup of the dictionaries, with meanings made up here.
    const EXPLAINS: &str = r#"<d:entry d:title="plum" class="entry"><span class="hg x_xh0"><span class="hw">plum<span class="gp tg_hw">1 </span></span>
        <span class="prx"> | <span d:prn="US" dialect="AmE" class="ph t_respell">pləm<d:prn/></span> | </span></span>
        <span class="sg"><span class="se1 x_xd0"><span class="x_xdh"><span class="posg"><span d:pos="1" class="pos"><span class="gp tg_pos">noun </span><d:pos/></span></span><span class="lg"><span class="reg">informal </span></span></span>
        <span class="se2 x_xd1 hasSn"><span class="gp sn">1 </span><span class="msDict x_xd2 t_first"><span d:def="1" class="df">a small test fruit<d:def/></span><span class="gp tg_df">: </span><span class="eg"><span class="ex">she ate it</span></span></span>
        <span class="msDict x_xd2 t_subsense"><span class="df">its tree</span></span></span>
        <span class="se2 x_xd1 hasSn"><span class="gp sn">2 </span><span class="msDict x_xd2 t_first"><span class="lg"><span class="reg">dated </span></span><span class="df">something very good</span></span></span></span></span>
        <span class="subEntryBlock t_phrasalVerbs"><span class="subEntry"><span class="l">plum up</span><span class="msDict t_core"><span class="df">to grow round</span></span></span></span></d:entry>"#;
    const TRANSLATES: &str = r#"<d:entry d:title="plum" class="entry" lang="ru"><span class="hwg x_xh0"><span d:dhw="1" class="hw">plum </span><span class="prx"><span dialect="BrE" class="ph">plʌm</span><span dialect="AmE" class="ph">pləm</span></span></span>
        <span class="gramb x_xd0"><span d:pos="1" class="ps x_xdh">noun <d:pos></d:pos></span><span class="semb x_xd1"><span class="trg x_xd2"><span class="ind">(fruit) </span><span d:def="1" class="trans">сли́ва<span class="gp tg_tr">, </span><d:def></d:def></span><span class="trans">сли́вка</span></span>
        <span class="exg"><span class="ex">a plum tree</span><span class="trg"><span class="trans">дерево</span></span></span></span></span></d:entry>"#;

    fn found(name: &str, languages: &[&str], record: &str) -> Found {
        Found { name: name.into(), languages: languages.iter().map(|l| l.to_string()).collect(), records: vec![record.into()] }
    }

    #[test]
    fn explains_first_and_takes_ipa_from_the_other() {
        let all = [found("Both", &["en", "ru"], TRANSLATES), found("One", &["en"], EXPLAINS)];
        let m = choose("Plum", "en", &all, &[]);
        assert_eq!(m.source.as_deref(), Some("One"));
        let group = Group { part: "noun, informal".into(), senses: vec!["a small test fruit".into(), "(dated) something very good".into()] };
        assert_eq!(m.entries, [Entry { headword: "plum".into(), pronunciation: Some("/pləm/".into()), groups: vec![group] }]);
    }

    #[test]
    fn translates_when_nothing_explains() {
        let m = choose("plum", "en-GB", &[found("Both", &["en", "ru"], TRANSLATES)], &[]);
        assert_eq!(m.entries[0].groups, [Group { part: "noun".into(), senses: vec!["(fruit) сли́ва, сли́вка".into()] }]);
        assert_eq!(choose("plum", "de", &[found("Both", &["en", "ru"], TRANSLATES)], &[]), Meaning::default());
    }

    #[test]
    fn finds_a_phrase_only_as_a_phrase() {
        let one = [found("One", &[], EXPLAINS)];
        let m = choose("plum up", "en", &one, &[("plum", one.to_vec())]);
        assert_eq!((m.entries[0].headword.as_str(), &m.entries[0].groups[0].senses), ("plum up", &vec!["to grow round".to_string()]));
        assert_eq!(choose("plum down", "en", &one, &[("plum", one.to_vec())]), Meaning::default());
    }

    #[test]
    fn reads_the_russian_dictionary() {
        let record = r#"<d:entry class="entry" lang="ru"><span class="hg x_xh0"><span class="hw">тест<span class="str">и́</span>ть </span></span><span class="sg"><span class="se1 x_xd0">
            <span class="x_xdh"><span class="gg"><span class="sy">несов. </span></span></span>
            <span class="se2 x_xd1 hasSn"><span class="x_xdh x_xdt"><span class="gp sn">1 </span><span class="lg"><span class="oup_label">разг. </span></span>
            <span class="msDict t_first"><span class="df">Пробовать. </span><span class="eg"><span class="ex">пример <span class="df">пояснение</span></span></span></span></span></span></span></span></d:entry>"#;
        let m = choose("тестить", "ru", &[found("Р", &["ru"], record)], &[]);
        assert_eq!(m.entries[0].groups, [Group { part: "несов.".into(), senses: vec!["(разг.) Пробовать.".into()] }]);
    }

    #[test]
    fn keeps_two_words_of_one_spelling_together() {
        let twice = Found { records: vec![EXPLAINS.into(), EXPLAINS.into()], ..found("One", &[], "") };
        let m = choose("plum", "en", &[twice], &[]);
        assert_eq!((m.entries.len(), m.entries[0].groups.len()), (1, 2));
    }

    #[test]
    fn tells_the_language_of_a_word() {
        assert_eq!(language_of("bank", Some("de")), "de");
        assert_eq!(language_of("bank", None), "en");
        assert_eq!(language_of("bank", Some("ru")), "en");
        assert_eq!(language_of("банк", Some("en-GB")), "ru");
        assert_eq!(language_of("банк", Some("uk")), "uk");
        assert_eq!(language_of("bank", Some("en-GB")), "en-GB");
    }

    /// Prints what this Mac says: `cargo test -p cho-ai says -- --ignored --nocapture`, words in CHO_WORDS.
    #[test]
    #[ignore]
    fn says_what_it_finds() {
        for word in std::env::var("CHO_WORDS").unwrap_or("busybody,mice,take off".into()).split(',') {
            println!("{word}: {}", serde_json::to_string_pretty(&define(word, Some("en"))).unwrap());
        }
    }
}
