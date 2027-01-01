<p align="center"><img src="docs/images/banner.svg" alt="cho: a calm book reader for the Mac, with a panda in the margin" width="860"></p>

<p align="center">
  <a href="https://github.com/gadski/cho/releases/latest">Latest version</a> ·
  <a href="#install">macOS 14.2 or later</a> ·
  <a href="LICENSE">MIT licence</a>
</p>

cho is a Mac app for reading EPUB and PDF books. A panda named cho sits in the margin. It explains and translates sentences, talks with you about what you have read, asks what you think, and quizzes you after a chapter. It takes care not to spoil what comes next.

cho is young (version 0.1). [Download it for the Mac](https://github.com/gadski/cho/releases/latest/download/cho.dmg), then see [how to open it the first time](#install).

![The panda opens a card beside a sentence and points something out](docs/images/panda-notices.png)

## Meet the panda

| Panda | What it is doing | What that means |
| --- | --- | --- |
| <img src="docs/images/panda-rest.svg" width="72" alt="A sleeping panda"> | **Resting** | It sleeps at the top of the margin, and now and then yawns or twitches an ear. Click it to talk about the book. |
| <img src="docs/images/panda-comment.svg" width="72" alt="A panda looking at you"> | **Has a comment** | It noticed something on this page. It speaks at most twice a chapter, and you can ignore it. |
| <img src="docs/images/panda-thinking.svg" width="72" alt="A panda chewing bamboo"> | **Thinking** | It chews bamboo until your answer starts. |
| <img src="docs/images/panda-open.svg" width="72" alt="A panda holding the edge of a card"> | **Answering** | It holds the card with your answer. |

You can switch its comments off in the settings.

## What it does

**Reading.** EPUB and PDF, with contents, search, highlights and notes. A PDF can be read as a book or as its original pages. If some pages may look wrong as a book, often because of a table, cho offers to have Claude check them. There are three text sizes and three themes: day, sepia and night. The line at the top shows how far you are in the book, the line at the bottom how far you are in the chapter, and the page number is at the bottom right. You can also comment on a sentence without highlighting it, and ask cho what it thinks of any of your notes. Your notes appear in the margins, on the side nearer to the sentence, as if written in pencil, with a wavy line under the sentence and an arrow to it. Click one to change it. To write on the page itself, about no sentence, double-click an empty margin. To highlight words in a note, drag over them and press <kbd>H</kbd>, or use the button in its window. In a narrow window only the line is shown, or a star for a note on the page, and a click opens the note. You can save your highlights and comments as a Markdown file.

![Notes in the margin, written in pencil](docs/images/notes.png)

**Explain and translate.** Click a sentence, then press <kbd>E</kbd> or <kbd>T</kbd>. The answer opens in the margin and never covers the text. You can translate into eleven languages.

**Build a vocabulary.** Double-click a word, or drag over a short phrase, and press <kbd>T</kbd>. You get its meaning from the dictionary of your Mac, then the translation that fits this sentence and a short explanation. cho saves the translation with the sentence under **Vocabulary** in the library, where you can search, filter by book and jump back to the place. Export the list as a table (CSV) or for Anki. In Anki, choose **File**, then **Import**. When you import a newer file later, Anki adds only the new words.

![A sentence translated into Russian, in the night theme](docs/images/translate.png)

**Discuss the book.** The chat gets only the text you have read. If the answer comes later in the book, cho says so, and you choose whether to hear it.

![The chat says that the book takes a question up later, and offers to tell anyway](docs/images/chat.png)

**Say what you think.** cho also asks. When a place in a chapter deserves it, the panda opens its eyes with a question about your own view, and after the chapter there are two more, about details you have read. There are no right answers. cho keeps what you write with the chapter and tells you what it makes of it. You can leave any question alone.

![The panda asks the reader a question beside a sentence of the book](docs/images/thoughts.png)

**After a chapter.** You get the main points and a short quiz. If you disagree with a point, argue with it. Nothing changes until you accept. To come back to them later, open **Contents** and choose **Points and quiz** beside the chapter. This needs a book with a table of contents.

![A quiz question with the right answer explained](docs/images/quiz.png)

**Let cho remember you.** This is off until you switch on **Remember me across books**, under **Memory** in the library. After each chapter, cho then keeps a few short sentences: some about you, such as your goals and interests, and some about what you took from this book. It uses them in later chats and comments, so it can connect a new book with one you read before. You can read, change and delete every sentence there.

The screenshots show excerpts from the *Meditations* of Marcus Aurelius, translated by George Long and Meric Casaubon (both public domain).

## Install

You need macOS 14.2 or later. The download runs on Apple silicon and Intel, but cho is tested by hand on Apple silicon only.

1. Download [cho.dmg](https://github.com/gadski/cho/releases/latest/download/cho.dmg) and open it.
2. Drag cho to your Applications folder.
3. Open cho. macOS says that Apple could not verify it. Click **Done**, not **Move to Trash**.
4. Open **System Settings**, then **Privacy & Security**. Scroll down to **Security** and click **Open Anyway**. The button is there for about an hour after step 3.
5. Enter your password, then open cho.
6. Drop a book on the window.

You do steps 3 to 5 once for each version you download yourself. macOS shows this warning because cho is not registered with Apple, which needs a paid developer account. Apple has not checked cho for malware. On macOS 14, skip steps 3 and 4: hold Control, click cho, and choose **Open**.

### Or install it with one command

If you use Terminal, this does the same as steps 1 to 5:

```bash
curl -fL https://github.com/gadski/cho/releases/latest/download/cho.app.tar.gz | tar -xz -C /Applications && open /Applications/cho.app
```

It downloads the newest cho from this page, puts it in your Applications folder and opens it. macOS shows no warning, because it gives that warning only for files from a browser or a similar app. That does not mean that Apple has checked cho. The command changes no setting of your Mac.

If you rarely use Terminal, macOS may stop the paste with "Possible malware, Paste blocked". It does so for commands copied from any website. Choose **Paste Anyway** only if you understand the command and trust cho. You can also read the code and [build cho yourself](#build-it-yourself).

### Update

When a new version is out, the library shows **Update to** and its number, next to **Add a book**. Nothing appears while you read.

1. Click **Update to**. cho downloads the new version and checks its signature.
2. Click **Restart to update**.

To look for a new version yourself, click **Check for updates** at the bottom of the library. Your books, highlights, vocabulary, settings and API key stay. If macOS then asks whether cho may use the key in your Keychain, enter the password of your Mac and click **Always Allow**.

Version 0.1.0 has no update button. Install the version after it by hand, as above: drag it to your Applications folder and choose **Replace**. All versions are on the [releases page](https://github.com/gadski/cho/releases).

### Build it yourself

You need:

- Apple's Command Line Tools: `xcode-select --install`
- [Rust](https://rustup.rs) 1.93 or later
- [Node.js](https://nodejs.org) 22.13 or later

Then run these commands in Terminal. The first build takes several minutes.

```bash
git clone https://github.com/gadski/cho.git
cd cho
npm --prefix ui ci
ui/node_modules/.bin/tauri build
```

The app is now at `target/release/bundle/macos/cho.app`. Drag it to your Applications folder, open it, and drop a book on the window.

## Connect the AI

Reading, search and highlights work without any AI. The panda's answers need Claude.

### With Claude Code

cho uses the Claude Code that is already on your Mac, with your own account.

1. [Install Claude Code](https://code.claude.com/docs/en/setup), version 2.1.354 or later. If you have an older one, run `claude update`.
2. Run `claude` in Terminal and sign in.
3. In cho, open a book, click **Discuss the book**, then the settings button at the top of the panel. It should say "Connected through Claude Code on this Mac."

Answers count towards the limits of your Claude account. In the same settings you can choose a lighter model, choose your languages, and turn off the main points and quiz that cho prepares early in each chapter.

### With an API key

Use this if you have no Claude plan or no Claude Code. Anthropic bills the key for each answer, and a Claude plan is separate.

1. Create a key in the [Claude Console](https://platform.claude.com/keys/api-keys). The account needs credit.
2. In cho, open a book, click **Discuss the book**, then the settings button at the top of the panel.
3. Under **Connection**, choose **API key**, paste the key and click **Save**. cho checks it and then says "Connected with your API key."

cho keeps the key in the Keychain of your Mac. **Remove key** deletes it from there. This way is new, and has been tested only against a stand-in for the API, not yet with a real key.

### If something goes wrong

| cho says | What to do |
| --- | --- |
| cho is not connected to Claude yet | Click **Connect Claude**, then choose Claude Code or an API key. |
| Claude Code is too old | Run `claude update` in Terminal. |
| Claude Code is signed out | Run `claude` in Terminal and sign in. |
| Your plan has reached its limit | Wait until the time shown. Reading still works. |
| Claude does not accept this API key | Copy the whole key again, or create a new one. |
| The account of your API key has no credit left | Add credit or raise the limit in the Claude Console. |

## Keys

| Key | Action |
| --- | --- |
| <kbd>→</kbd> or <kbd>Space</kbd>, <kbd>←</kbd> | Next page, previous page |
| <kbd>H</kbd> | Highlight the sentence, or remove its highlight |
| <kbd>M</kbd> | Comment on the sentence without highlighting it |
| <kbd>N</kbd> | Write on the page, beside the pointer or at the top of the margin |
| <kbd>⇧</kbd> <kbd>⌘</kbd> <kbd>H</kbd> | Highlight the selected words of the note you are writing, or all of it |
| <kbd>E</kbd>, <kbd>T</kbd>, <kbd>A</kbd> | Explain, translate, ask |
| <kbd>D</kbd> | Discuss the book |
| <kbd>C</kbd> | Contents |
| <kbd>O</kbd> | Original pages of a PDF, on or off |
| <kbd>⌘F</kbd> | Search the book |
| <kbd>⌘+</kbd>, <kbd>⌘−</kbd> | Larger or smaller text |
| <kbd>⌘[</kbd> | Back to where you were before a jump |
| <kbd>Esc</kbd> | Close |

## Your books and your privacy

- Your library stays on your Mac, in `~/Library/Application Support/app.cho.reader`.
- When you use the AI, book text goes to Anthropic through your own Claude account or API key. An explanation sends the sentence and the text around it. The chat sends what you have read and your highlights, and later passages only when you ask for them.
- When you let Claude check doubtful pages of a PDF, cho sends the text of those pages and the pages beside them. It asks you first, once for each book.
- To prepare the main points and quiz, cho sends the whole chapter once you have read a tenth of it. You can turn this off.
- If you switch on the memory, cho sends your highlights, comments, questions, your answers to its questions and the quiz, and changed points to Claude after each chapter, to make memories of them. The memories are kept on your Mac and go to Claude with your questions, also in other books. cho tells Claude to leave out health, sexuality, religion, politics and private facts about other people. When you change or delete a memory, or switch the memory off, cho also ends the conversations that held it.
- cho keeps your conversations and your answers to its questions on your Mac. Claude Code keeps its own copy, which cho deletes when you start a new conversation or remove the book.
- cho asks GitHub for the number of the newest version when it opens, and once a day while it is open. It downloads that version only when you click. The request says nothing about you or your books, but GitHub sees your IP address, as any website does.
- cho has no sign-in of its own and does not read your Claude login. An API key is stored only in the macOS Keychain.

## Work on cho

The core is written in Rust, the interface in Svelte, and Tauri puts them in a Mac app. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how it fits together, and [CONTRIBUTING.md](CONTRIBUTING.md) how to take part.

```bash
ui/node_modules/.bin/tauri dev                        # run the app while you change it
cargo test -p cho-core -p cho-ai                      # test the core and the assistant
npm --prefix ui run check && npm --prefix ui test     # check and test the interface
```

GitHub builds and tests the Mac app for every pull request ([mac-app.yml](.github/workflows/mac-app.yml)). To publish a new version, raise `version` in `Cargo.toml`, run `cargo check` to update `Cargo.lock`, and merge both to `main` once the pull request has passed, including the start on Apple silicon. Everyone who has cho is then offered that version. Updates are signed with a key that is kept in the secrets of this repository.

## Licence and credits

cho is free to use, change and share under the [MIT licence](LICENSE).

The fonts are [Literata](https://github.com/googlefonts/literata), [Golos Text](https://github.com/googlefonts/golos-text) and [Caveat](https://github.com/googlefonts/caveat), all under the SIL Open Font License 1.1. PDFs are read with [PDF.js](https://mozilla.github.io/pdf.js/), under the Apache License 2.0.

cho is an independent project. Anthropic did not make it and does not endorse it.
