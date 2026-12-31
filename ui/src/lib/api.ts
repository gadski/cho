// Typed access to the Rust core. Inside the app calls go through Tauri; in a plain browser
// they go to the dev bridge.
import { invoke, isTauri } from '@tauri-apps/api/core';
import type { Part } from './assist';
import type { Layout } from './pdf-layout';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';

export interface Pos { section: number; offset: number }
export interface Book {
  id: string; format: 'epub' | 'pdf'; title: string; author: string; language: string | null;
  cover: string | null; indexed: boolean;
  /** A PDF that also reads as a book, so its sections are chapters and not pages. */
  reflowed: boolean; addedAt: number; openedAt: number | null;
  progress: number; highlights: number;
}
export interface SectionInfo { path: string; len: number; main: boolean }
export interface Chapter { index: number; depth: number; title: string; start: Pos; end: Pos; kind: 'body' | 'front' | 'back' | 'notes' }
export const BARE = 'none';
export type Side = 'left' | 'right';
/** The margin that a note on the page is in, or null for a highlight or comment, which has a passage. */
export const onPage = (h: { color: string }): Side | null => (h.color === 'page-left' ? 'left' : h.color === 'page-right' ? 'right' : null);
export interface Highlight {
  id: string; book: string; bookTitle: string; section: number; start: number; end: number;
  text: string; chapter: string | null; note: string; createdAt: number;
  /** `BARE` for a comment that leaves the passage without colour, `page-left` or `page-right` for a note on the page. */
  color: string;
}
export interface Hit {
  section: number; start: number; end: number;
  before: string; exact: string; after: string; chapter: string | null;
}
export interface OpenBook {
  book: Book; sections: SectionInfo[]; chapters: Chapter[]; position: Pos | null; highlights: Highlight[];
}
export interface Section {
  html: string; len: number; stylesheets: string[]; styles: string[];
  bodyClass: string; lang: string | null; dir: string | null;
}
export interface PdfIndex {
  title: string | null; author: string | null; pages: string[];
  toc: { depth: number; title: string; section: number; offset: number }[]; cover: string | null;
  /** Null when the pages do not make a readable book. */
  layout: Layout | null;
}
/** The text of a printed page, and where its letters are in the book. */
export interface PdfPage { text: string; places: PagePlace[] }
export interface PagePlace {
  section: number; start: number; end: number; text: string;
  /** Offset on the page, offset in the section, number of letters. */
  pieces: [number, number, number][];
}

export const inApp = isTauri();
/** Where files from inside books are served. */
export const BOOK_URL = inApp ? 'book://localhost' : '/book';

async function call<T>(method: string, params: object = {}): Promise<T> {
  if (inApp) return invoke<T>('call', { method, params });
  const response = await fetch(`/api/${method}`, {
    method: 'POST',
    headers: { 'X-Cho': '1' },
    body: JSON.stringify(params),
  });
  const body = await response.json();
  if (!response.ok) throw body;
  return body as T;
}

export const api = {
  books: () => call<Book[]>('library.list'),
  importBook: (path: string) => call<Book>('library.import', { path }),
  chapterLeft: (book: string) => call<[string, number] | null>('library.chapter', { book }),
  removeBook: (book: string) => call<null>('library.remove', { book }),
  open: (book: string) => call<OpenBook>('book.open', { book }),
  section: (book: string, section: number) => call<Section>('book.section', { book, section }),
  link: (book: string, section: number, href: string) => call<Pos | null>('book.link', { book, section, href }),
  search: (book: string, query: string) => call<Hit[]>('book.search', { book, query }),
  parts: (book: string) => call<Part[]>('book.parts', { book }),
  /** Hyphens that only broke a word at a line end are soft in the text. */
  pdfPage: (book: string, page: number) => call<PdfPage>('pdf.page', { book, page }),
  pdfWhere: (book: string, pos: Pos) => call<[number, number] | null>('pdf.where', { book, ...pos }),
  /** Pages the quick reading was unsure about and Claude has not looked at. */
  pdfDoubts: (book: string) => call<{ pages: number[]; total: number }>('pdf.doubts', { book }),
  addPdfImage: (book: string, name: string, data: string) => call<null>('pdf.image', { book, name, data }),
  indexPdf: (book: string, index: PdfIndex) => call<null>('pdf.index', { book, ...index }),
  setPosition: (book: string, pos: Pos) => call<null>('reading.position', { book, ...pos }),
  recordReading: (book: string, section: number, start: number, end: number, ms: number) =>
    call<boolean>('reading.record', { book, section, start, end, ms: Math.round(ms) }),
  markRead: (book: string, pos: Pos) => call<null>('reading.mark', { book, ...pos }),
  highlightsMarkdown: (book: string | null) => call<string>('highlights.markdown', { book }),
  highlights: (query = '') => call<Highlight[]>('highlights.list', { query }),
  addHighlight: (h: { book: string; section: number; start: number; end: number; color?: string; note?: string }) =>
    call<Highlight>('highlights.add', h),
  updateHighlight: (id: string, change: { note?: string; color?: string }) =>
    call<Highlight>('highlights.update', { id, ...change }),
  deleteHighlight: (id: string) => call<null>('highlights.delete', { id }),
  setting: <T>(key: string) => call<T | null>('settings.get', { key }),
  setSetting: (key: string, value: unknown) => call<null>('settings.set', { key, value }),
};

export async function pickBooks(): Promise<string[]> {
  if (inApp) return invoke<string[]>('pick_books');
  const path = prompt('Path of an EPUB or PDF file');
  return path ? [path] : [];
}

export async function saveText(name: string, text: string): Promise<boolean> {
  if (inApp) return invoke<boolean>('save_text', { name, text });
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([text], { type: 'text/plain' }));
  link.download = name;
  link.click();
  return true;
}

export function openUrl(url: string) {
  if (inApp) void invoke('open_url', { url }).catch(console.error);
  else window.open(url, '_blank', 'noopener');
}

/** Books dropped on the window or opened from Finder. */
export async function onIncomingBooks(add: (paths: string[]) => void, hover: (over: boolean) => void) {
  if (!inApp) return;
  const opened = async () => {
    const paths = await invoke<string[]>('take_opened');
    if (paths.length) add(paths);
  };
  await listen('books-opened', opened);
  await opened();
  await getCurrentWebview().onDragDropEvent(({ payload }) => {
    hover(payload.type === 'enter' || payload.type === 'over');
    if (payload.type === 'drop' && payload.paths.length) add(payload.paths);
  });
}

/** Reads aloud with a voice of the Mac. The same text again, while it is being read, stops it. */
export async function speak(text: string, bookLanguage: string | null) {
  if (inApp) return invoke<void>('speak', { text, bookLanguage });
  const again = speechSynthesis.speaking && spoken === text;
  speechSynthesis.cancel();
  if (again) return;
  const words = new SpeechSynthesisUtterance(text);
  words.lang = /[\u0400-\u052f]/.test(text) ? 'ru' : (bookLanguage ?? 'en');
  speechSynthesis.speak(words);
  spoken = text;
}
let spoken = '';

export function hush() {
  if (inApp) void invoke('hush').catch(console.error);
  else globalThis.speechSynthesis?.cancel();
}
