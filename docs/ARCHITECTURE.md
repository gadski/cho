# How cho is built

A Rust core holds the books and everything known about them. A small Tauri app shows a Svelte
interface in the system web view. The two speak through one function.

| Folder | What it does |
| --- | --- |
| `crates/core` | Import, text extraction, search, position, what was read, highlights. SQLite. No interface code. |
| `src-tauri` | The Mac app: windows, dialogs, files opened from Finder, the `book://` scheme. |
| `crates/dev-bridge` | Serves the core over `127.0.0.1` so the interface also runs in a plain browser. Development only. |
| `ui` | Svelte and TypeScript. `ui/src/lib/design.ts` holds every colour, size, margin and font. |

## Commands

Run from the repository root, after `npm --prefix ui install`.

```bash
ui/node_modules/.bin/tauri dev          # run the app while working on it
ui/node_modules/.bin/tauri build        # target/release/bundle/macos/cho.app
cargo test -p cho-core
npm --prefix ui run check && npm --prefix ui test
```

In a browser: `CHO_DATA=.dev-data cargo run -p cho-dev-bridge -- sample_books/*.epub`, then
`npm --prefix ui run dev` and open http://localhost:4710.

`CHO_DATA` moves the library to another folder. Without it the library is in
`~/Library/Application Support/app.cho.reader`: `cho.db` and a copy of each book in `books/`.

## Places in a book

A place is `Pos { section, offset }`. A section is a file of an EPUB in reading order, or a page of a PDF.
The offset counts UTF-16 units in the section's text, which is how JavaScript counts too.

The core writes the HTML the reader shows, and the text it stores is exactly the text nodes of that HTML.
So an offset means the same in Rust and on the page. Two rules keep it that way:

- Never add or remove text in the page. Highlights are painted with the CSS Custom Highlight API.
- After changing what `render.rs` emits, raise `TEXT_VERSION` in that file. Books are then extracted
  again, and positions and highlights are found again by their saved quote and surroundings.

PDF text comes from pdf.js in the web view, once, at import (`pdf.index`).

## What counts as read

`position` is where the reader is. `readRanges` is what the reader has read. A jump moves the first and
not the second. A page counts as read when it was on screen long enough to read at 1200 words a minute,
and at least 0.7 seconds. "Mark as read up to this page" is for books read elsewhere.

## Calling the core

`cho_core::api::call(&core, method, params)`, or the methods of `cho_core::Core` directly from Rust.

| Method | Use |
| --- | --- |
| `reading.context` | Position, current chapter, chapters with the share read, read ranges. No book text. |
| `book.parts` | Chapters for prepared material: `kind`, `words`, `textHash`, all `titles`. Entries under 800 words are joined to the next one. A book without contents is cut into blocks of 5000 words. |
| `book.text` | Text between two places, with `[Image: …]` where an image has a description. |
| `book.search` | `scope` is `all`, `read` or `unread`. |
| `book.quote` | Finds a loosely quoted sentence between two places and returns its offsets. |
| `highlights.add`, `.update`, `.list`, `.delete`, `.markdown` | Highlights and notes. |
| `settings.get`, `.set` | Any JSON value by key. |

To avoid spoilers, ask for text only up to `position`, and search with `scope: "read"`.
Offsets belong to the text of `Core::text`. The image notes in `book.text` are extra, so turn a quote
from an answer back into a place with `book.quote`, not by counting.

## Adding the assistant

Nothing of it is here yet. The places it plugs into:

- Rust: a new crate beside `crates/core` that takes a `&Core`, and new commands in `src-tauri/src/main.rs`.
- The selection menu in `ui/src/Reader.svelte` (`{#if selected}`), where Explain, Translate and Ask go.
  `selected` has the section, the offsets, the text and its box on screen.
- The free margin right of the text: `place.margin` is its left edge, or null when the window is too narrow.
- `chapter` and `progress` in `Reader.svelte` tell when a chapter ends.

The app is not sandboxed, because running Claude Code needs that.

## Security

Books are untrusted. The core drops scripts, handlers and unknown elements. The page sits in an iframe
with a policy that forbids scripts and the network, and `book://` never serves markup.
