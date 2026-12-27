// What the reader needs from a book view. EPUB and PDF each implement it.
import type { TextMap, Span } from './anchors';
import type { Highlight, Pos } from './api';
import type { Size, Theme } from './design';

export interface Style { theme: Theme | 'system'; size: Size; zoom: number }
export const DEFAULT_STYLE: Style = { theme: 'system', size: 'medium', zoom: 1 };
/** A style whose theme has been worked out. */
export type Shown = Style & { theme: Theme };

/** A box in window coordinates. */
export interface Box { left: number; top: number; right: number; bottom: number }

export interface Selected extends Span { section: number; text: string; box: Box }

export interface Place {
  section: number; start: number; end: number;
  /** One-based page within the section (EPUB) or the document (PDF). */
  page: number; pages: number;
  /** Where the free margin begins in window coordinates, or null if the window is too narrow. */
  margin: number | null;
}

export interface ViewEvents {
  /** `moved` is false when only the layout changed, so the saved position must not change. */
  place(place: Place, moved: boolean): void;
  select(selected: Selected | null): void;
  highlight(id: string, box: Box): void;
  link(href: string, section: number): void;
  key(event: KeyboardEvent): void;
}

export interface BookView {
  goTo(pos: Pos, flash?: Span): Promise<void>;
  next(): void;
  prev(): void;
  setHighlights(all: Highlight[]): void;
  setStyle(style: Shown): void;
  /** Selects the sentence under the pointer. Returns false if there is none. */
  selectAtPointer(): boolean;
  clearSelection(): void;
  destroy(): void;
}

/** A piece of text on screen: an EPUB section or one PDF page. */
export interface Layer { map: TextMap; section: number }

type HighlightWindow = Window & typeof globalThis;

/** Paints with the CSS Custom Highlight API, which leaves the DOM and its offsets untouched. */
export function paint(win: Window, layers: Layer[], all: Highlight[]) {
  const w = win as HighlightWindow;
  const ranges = layers.flatMap(({ map, section }) =>
    all.filter((h) => h.section === section).map((h) => map.range(h)),
  );
  w.CSS.highlights.set('cho-mark', new w.Highlight(...ranges.filter((r) => r !== null)));
}

export function flash(win: Window, range: Range | null) {
  const w = win as HighlightWindow;
  if (!range) return;
  const mark = new w.Highlight(range);
  mark.priority = 1;
  w.CSS.highlights.set('cho-flash', mark);
  setTimeout(() => {
    if (w.CSS?.highlights.get('cho-flash') === mark) w.CSS.highlights.delete('cho-flash');
  }, 1800);
}
