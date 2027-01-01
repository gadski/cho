# How cho is built

A Rust core holds the books and everything known about them. A small Tauri app shows a Svelte
interface in the system web view. The two speak through one function.

| Folder | What it does |
| --- | --- |
| `crates/core` | Import, text extraction, search, position, what was read, highlights. SQLite. No interface code. |
| `crates/ai` | The assistant: explains, translates, talks about the book, prepares chapters. Runs Claude Code. |
| `src-tauri` | The Mac app: windows, dialogs, updates, files opened from Finder, the `book://` scheme. |
| `crates/dev-bridge` | Serves the core over `127.0.0.1` so the interface also runs in a plain browser. Development only. |
| `ui` | Svelte and TypeScript. `ui/src/lib/design.ts` holds every colour, size, margin and font. |

## Commands

Run from the repository root, after `npm --prefix ui install`.

```bash
ui/node_modules/.bin/tauri dev          # run the app while working on it
ui/node_modules/.bin/tauri build        # target/release/bundle/macos/cho.app; set CARGO_TARGET_DIR while cho runs from there
cargo test -p cho-core -p cho-ai
npm --prefix ui run check && npm --prefix ui test
```

In a browser: `CHO_DATA=.dev-data cargo run -p cho-dev-bridge -- sample_books/*.epub`, then
`npm --prefix ui run dev` and open http://localhost:4710.

`CHO_DATA` moves the library to another folder. Without it the library is in
`~/Library/Application Support/app.cho.reader`: `cho.db` and a copy of each book in `books/`.

## Places in a book

A place is `Pos { section, offset }`. A section is a file of an EPUB in reading order, or a chapter of a PDF (a page, when the PDF cannot be read as a book).
The offset counts UTF-16 units in the section's text, which is how JavaScript counts too.

The core writes the HTML the reader shows, and the text it stores is exactly the text nodes of that HTML.
So an offset means the same in Rust and on the page. Two rules keep it that way:

- Never add or remove text in the page. Highlights are painted with the CSS Custom Highlight API.
- After changing what `render.rs` emits, raise `TEXT_VERSION` in that file. Books are then extracted
  again, and positions and highlights are found again by their saved quote and surroundings.

PDF text comes from pdf.js in the web view, once, at import (`pdf.index`). `ui/src/lib/pdf-text.ts` finds
its paragraphs, and its contents: the outline, or else a printed contents page whose lines are links.
Raise `PDF_TEXT_VERSION` in `store.rs` when that changes, and PDFs are read again when next opened.

**A PDF becomes a book.** `ui/src/lib/pdf-layout.ts` finds the blocks of each page: paragraphs,
headings, notes, tables, code, figures. A block holds only ranges of page text, never words, so a
mistake in it cannot change what the author wrote. `crates/core/src/layout.rs` builds the sections
from them, with a map between book and page offsets. The reader shows that book like an EPUB, and
the original pages on request; `PageMap` in `anchors.ts` turns page offsets into book offsets, so
highlights are the same in both. Page numbers are those of the PDF. An EPUB has none, so
`progress.ts` counts a page for every 1000 letters. Pages the web view was unsure about are kept as `doubts`.
Scans have no layout and keep one section per page.

When a PDF is read again, `replace_index` moves highlights, the position and read ranges through
the pages: old book, page, new book. `Core::on_moved` lets the assistant do the same for its places.

**Claude can check doubtful pages**, once the reader agrees (`ui/src/CheckPdf.svelte`, setting
`check:<book>`). `crates/ai/src/repair.rs` sends the blocks around the doubt with every word numbered,
and a sketch of where the words stand. The answer only says which numbers belong together. It is
refused unless it uses every word once, and `layout::replace` checks that again. Repairs are kept in
`pdf_checks` apart from the quick reading, wait there until the book is opened again, and are put
back after a new quick reading if the page text is the same.

Known limits: formulas inside a sentence are text and can lose signs (those on their own lines are
pictures); a table that the quick reading did not notice raises no doubt, so nobody checks it;
scans have no text at all.

A PDF stores printed lines, so words are cut at line ends. The core marks each such hyphen without
changing the length of the text: a soft hyphen if it only broke the word, U+2011 if it belongs to it.
`join_lines` puts the words together. Everything meant for reading has been through it.

## What counts as read

`position` is where the reader is. `readRanges` is what the reader has read. A jump moves the first and
not the second. A page counts as read when it was on screen long enough to read at 1200 words a minute,
and at least 0.7 seconds. "Mark as read up to this page" is for books read elsewhere.

## Calling the core

`cho_core::api::call(&core, method, params)`, or the methods of `cho_core::Core` directly from Rust.

| Method | Use |
| --- | --- |
| `reading.context` | Position, current chapter, chapters with the share read, read ranges. No book text. |
| `book.parts` | Chapters for prepared material: `kind`, `words`, `textHash`, all `titles`. Entries under 800 words are joined to the next one, and very detailed contents are used only down to the level where entries average 1500 words. A book without contents is cut into blocks of 5000 words. |
| `book.text` | Text between two places, with `[Image: …]` where an image has a description. |
| `book.search` | `scope` is `all`, `read` or `unread`. |
| `book.quote` | Finds a loosely quoted sentence between two places and returns its offsets. |
| `highlights.add`, `.update`, `.list`, `.delete`, `.markdown` | Highlights and notes. |
| `settings.get`, `.set` | Any JSON value by key. |

A comment without a highlight is stored as a highlight with the colour `none`. An older cho shows it in yellow.
A note on the page, about no sentence, has the colour `page-left` or `page-right`. Its range is only the line beside it, which keeps it in place
when the text size changes. The core returns it with an empty `text`, so nothing quotes or explains that line. An older cho shows the line in yellow.

Notes look as if the reader wrote them into the book with a pencil. `ui/src/Pencil.svelte` puts them on the `sheet` of a view, which lies over
the text and moves with it, so the page itself is not changed. `ui/src/lib/pencil.ts` draws the lines and places the words.
The id of a note is the seed of its lines, so they look the same each time. Without a margin only the underline is shown.
A note goes to the margin that its sentence is nearer to. The left margin is used only if the window is wide enough.
Words that the reader highlights in a note are stored in its text as `==words==` (`ui/src/lib/marks.ts`), which many Markdown editors also show as a highlight.
The reader never sees the signs: the field for the note holds plain text and the marks move with it. An older cho shows them.
cho gets a note on the page without a `quote`. The line beside it goes along as `beside`, only to say where the note stands.

To avoid spoilers, ask for text only up to `position`, and search with `scope: "read"`.
Offsets count in the stored text (`Core::section_text`). `Core::text` and `book.text` return text for
reading, with words joined and image notes added, so turn a quote from an answer back into a place
with `book.quote`, not by counting.

## The assistant

`crates/ai` holds everything the AI does. `Assistant::call(method, params, out)` is its one entry, and
`out` gets events while an answer is written. The app exposes it as the `assist` command, the dev bridge
as `POST /api/assist/<method>`. The interface side starts in `ui/src/lib/assist.ts`.

| File | What it does |
| --- | --- |
| `claude.rs` | Finds, checks and runs Claude Code (`claude -p`, no tools, a cleared environment). All errors have a `kind`. |
| `provider.rs` | What both ways to Claude share: the errors, a request (`Spec`), a running conversation (`Talk`). |
| `api.rs` | The Claude API with the reader's own key, over plain HTTP. Conversations are kept in memory. |
| `keys.rs` | The API key, in the macOS Keychain. |
| `prompts.rs` | Every prompt and answer schema. Raise `PREP_VERSION` when prepared chapters should be made again. |
| `reading.rs` | What the reader has seen, and search in the rest. |
| `chat.rs` | The conversation about a book, and answers from further ahead. |
| `chapters.rs` | Main points, quiz, the charm's comments and the questions about the reader's thoughts, prepared once 10% of a chapter is read. |
| `memory.rs` | What cho remembers about the reader and from each book, if the reader wants it. |
| `words.rs` | The vocabulary: which translations are words, their sentences, and the files for Anki and spreadsheets. |
| `dictionary.rs` | What the dictionaries of the Mac say about a word, and the language of a word. |
| `repair.rs` | Checks of doubtful PDF pages. |
| `store.rs` | `assistant.db`, beside `cho.db`. |

Rules that are easy to break:

- **No spoilers.** The chat is never sent unread text, so it cannot leak it. "Tell me anyway" answers in a
  copy of the conversation that is thrown away, and its answer never goes back into the chat.
- Put all text from books and readers through `esc()`, and start every message with a tag. Claude Code
  turns `@path` into the file's contents and a leading `/` into a command, even with tools switched off.
- Prepared chapters cover text the reader has not reached. Only what is on or before the page may be shown.
- A translated word or phrase of up to six words goes to `words`, keyed by its sentence, because the same word means something else in another one. Longer passages and whole sentences go to `answers`.
- Meanings come from the dictionaries switched on in the Dictionary app, through private calls of macOS that are found while cho runs.
  Without them the card shows only the answer. The texts are licensed to Apple, so never store, export or send them, or put them into tests.
  `CHO_WORDS=bank,mice cargo test -p cho-ai says -- --ignored --nocapture` prints what a Mac finds.
- `words` is made on first use, together with the words among older answers. `user_version` stays 1, so an older cho still opens the file.
- `sentences` in `text.rs` finds the same sentence as `sentences` in `anchors.ts`. Change them together.
- The Anki file names each note by the id of its word. Never change how that id is made, or a second import doubles every card.
- **Memory is off by default** (`Settings::memory`). While it is off, nothing is looked at and nothing is told.
  With it on, `follow` looks at a book when the reader is in another chapter, and `open` looks at the other books once more.
  Only lines that were not seen before are sent (`memory_books.seen` holds their marks), so a deleted memory does not come back from old notes.
  Answers from further ahead are never looked at.
- A change by the reader must go through `reader_changes_memory`. It stops what is under way from being kept, and ends the conversations
  that were told the old memories. Comments already prepared for a chapter stay as they are.
- A book without contents gets questions but no main points or quiz, because its parts are cut at arbitrary places.
- A PDF scrolls, so its chapter end does not take over the page. The footer offers it once the next chapter begins.
- cho asks what the reader thinks: in the margin, where a comment has `ask`, and at the chapter end (`ui/src/Thought.svelte`). These questions have no right answer, so
  never grade them. An answer goes to `chat.ask` with `thought`, is saved in the table `thoughts` before cho replies, and is in the chat after its question.
  Chapters prepared before `PREP_VERSION` 2 have no such questions. `thoughts.prepare` adds them when the reader asks.
- The charm speaks at most twice a chapter, once if its comments go unopened (`chapters.rs`, `ui/src/lib/charm.ts`).
- The sleeping panda moves for a few seconds at a time and never loops (`ui/src/lib/idle.ts`). Between moves nothing is animated, and with Reduce Motion it never moves.
- The API key goes in through `key.set` and never comes back out. Only its last four characters do. Never log it.
- The API refuses a conversation whose past was changed, so `api::Talk` only adds to it.
- Changing the provider or the model starts new conversations. The chat's messages are ours, so it goes on.

`cargo test -p cho-ai` runs it against stand-ins for Claude Code (`crates/ai/tests/claude.py`) and for the API
(`crates/ai/tests/api.rs`). `CHO_API_URL=http://127.0.0.1:<port>` points the app at a stand-in; other
addresses are ignored.
The app is not sandboxed, because running Claude Code needs that.

## Updates

`src-tauri/src/update.rs` finds, downloads and installs new versions with Tauri's updater.
`ui/src/lib/updates.svelte.ts` holds the state, and only the library and the highlights show it. Never show it over a book.

- cho reads `latest.json` from the newest GitHub release. `mac-app.yml` makes it, with `cho.app.tar.gz` and its signature.
- The public half of the signing key is in `tauri.conf.json`. The private half is in the repository secrets
  `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and in klim's backup. If it is lost,
  no installed cho accepts another update. The signature also covers the version number, so an old version cannot pose as a new one.
- cho is signed without an Apple certificate, so the Keychain knows it only by the fingerprint of one build. The old version
  therefore starts the new one with `--take-key` and passes the API key through a pipe, and the new one saves it as its own.
  Every later version must keep understanding `--take-key`, or the reader is asked for the password of the Mac.
- The library is outside the app, so replacing the app does not touch it. A new version must still read an old `cho.db`.
- `mac-app.yml` also builds an older cho with the feature `rehearse-update` and lets it replace itself with the new build, on both kinds of Mac.

## The first install

`cho.dmg` opens a window with a picture behind the icons. Everything for it is in `src-tauri/dmg`: `window.html` is the picture,
`render.sh` turns it into PNG files, and `window.py` places the icons. `mac-app.yml` makes the disk image with dmgbuild, because
Tauri leaves the window plain on GitHub's machines. It also takes a picture of the window in light and dark mode: see the
files called `screen-…` of each run. There are two versions of the picture, with and without help for the macOS warning.
[SIGNING.md](SIGNING.md) says how to sign cho with Apple, which removes that warning.

## Security

Books are untrusted. The core drops scripts, handlers and unknown elements. The page sits in an iframe
with a policy that forbids scripts and the network, and `book://` never serves markup.
