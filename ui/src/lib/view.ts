// What the reader needs from a book view. EPUB and PDF each implement it.
import type { Places, Span } from './anchors';
import { BARE, type Highlight, type Pos } from './api';
import type { Size, Theme } from './design';

export interface Style { theme: Theme | 'system'; size: Size; zoom: number }
export const DEFAULT_STYLE: Style = { theme: 'system', size: 'medium', zoom: 1 };
/** A style whose theme has been worked out. */
export type Shown = Style & { theme: Theme };

/** A box in window coordinates. */
export interface Box { left: number; top: number; right: number; bottom: number }

/** A piece of text and the section it is in. */
export interface Spot extends Span { section: number }

export interface Selected extends Spot { text: string; box: Box }

export interface Place {
  section: number; start: number; end: number;
  /** One-based page within the section (EPUB) or the document (PDF). */
  page: number; pages: number;
  /** Nothing comes before or after what is on screen. */
  first: boolean; last: boolean;
  /** Where the free margin begins in window coordinates, or null if the window is too narrow. */
  margin: number | null;
  /** The strip at the right edge of the window is free. A PDF page that is zoomed in covers it. */
  gutter: boolean;
  /** More text on screen: a printed page can hold the end of one chapter and the start of another. */
  rest?: Spot[];
}

export interface ViewEvents {
  /** `moved` is false when only the layout changed, so the saved position must not change. */
  place(place: Place, moved: boolean): void;
  select(selected: Selected | null): void;
  highlight(id: string, box: Box): void;
  link(href: string, section: number): void;
  key(event: KeyboardEvent): void;
  /** Asked before moving forward a page. True keeps the page, because something else is shown. */
  forward(): boolean;
}

export interface BookView {
  goTo(pos: Pos, flash?: Span): Promise<void>;
  next(): void;
  prev(): void;
  /** A swipe over something that lies on the page. */
  wheel(event: WheelEvent): void;
  setHighlights(all: Highlight[]): void;
  setStyle(style: Shown): void;
  /** Selects the sentence under the pointer. Returns false if there is none. */
  selectAtPointer(): boolean;
  clearSelection(): void;
  /** Where a piece of text is in the window, or null when it is not drawn. */
  boxOf(at: Spot): Box | null;
  /** Tints the passage that an answer is about. */
  mark(at: Spot | null): void;
  destroy(): void;
}

/** A piece of text on screen: an EPUB section or one PDF page. */
export interface Layer { map: Places; section: number }

type HighlightWindow = Window & typeof globalThis;

/**
 * Shows ranges under one name. The registered highlight is emptied and filled again, never replaced
 * or deleted: WebKit then leaves the old colour on screen until something else redraws the text.
 */
function show(w: HighlightWindow, name: string, ranges: Range[], priority = 0) {
  let shown = w.CSS.highlights.get(name);
  if (!shown) {
    shown = new w.Highlight();
    shown.priority = priority;
    w.CSS.highlights.set(name, shown);
  }
  shown.clear();
  for (const range of ranges) shown.add(range);
}

/** Paints with the CSS Custom Highlight API, which leaves the DOM and its offsets untouched. */
export function paint(win: Window, layers: Layer[], all: Highlight[], asked: Spot | null) {
  const w = win as HighlightWindow;
  const find = (spots: Spot[]) => layers
    .flatMap(({ map, section }) => spots.filter((s) => s.section === section).map((s) => map.range(s)))
    .filter((r) => r !== null);
  show(w, 'cho-ask', find(asked ? [asked] : []));
  show(w, 'cho-comment', find(all.filter((h) => h.color === BARE)));
  show(w, 'cho-mark', find(all.filter((h) => h.color !== BARE)), 1); // A saved sentence stays yellow while cho talks about it.
}

/** The box around a range, moved by where its document sits in the window. */
export function boxOf(range: Range | null, { x, y }: { x: number; y: number }): Box | null {
  const rects = [...(range?.getClientRects() ?? [])].filter((r) => r.width > 0);
  if (!rects.length) return null;
  return {
    left: Math.min(...rects.map((r) => r.left)) + x,
    top: Math.min(...rects.map((r) => r.top)) + y,
    right: Math.max(...rects.map((r) => r.right)) + x,
    bottom: Math.max(...rects.map((r) => r.bottom)) + y,
  };
}

const flashes = new WeakMap<Window, ReturnType<typeof setTimeout>>();

export function flash(win: Window, range: Range | null) {
  const w = win as HighlightWindow;
  if (!range) return;
  clearTimeout(flashes.get(win));
  show(w, 'cho-flash', [range], 2);
  flashes.set(win, setTimeout(() => w.CSS?.highlights.get('cho-flash')?.clear(), 1800));
}
