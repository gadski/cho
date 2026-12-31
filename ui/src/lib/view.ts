// What the reader needs from a book view. EPUB and PDF each implement it.
import type { Places, Span } from './anchors';
import { BARE, onPage, type Highlight, type Pos, type Side } from './api';
import type { Size, Theme } from './design';

export interface Style { theme: Theme | 'system'; size: Size; zoom: number }
export const DEFAULT_STYLE: Style = { theme: 'system', size: 'medium', zoom: 1 };
/** A style whose theme has been worked out. */
export type Shown = Style & { theme: Theme };

/** A box in window coordinates. */
export interface Box { left: number; top: number; right: number; bottom: number }

/** A piece of one line of text, on the sheet for notes. */
export interface Line {
  left: number; right: number;
  /** About where the letters stand, and half the height of a small letter above it. */
  base: number; middle: number;
  /** Where the text of the whole line ends. An arrow from the margin comes this far. Infinity when other text is in its way. */
  edge: number;
  /** The same at the left: where the text of the whole line begins, or -Infinity. */
  start: number;
}

/** The lines of a passage that are on screen, from the top. */
export interface Passage {
  lines: Line[];
  /** The passage begins here, and not on a page before. */
  begins: boolean;
}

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
  /** Where the text begins in window coordinates. Everything to the left of it is free. */
  before: number;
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
  /** A double click in an empty margin, at a height in the window. */
  margin(side: Side, y: number): void;
  link(href: string, section: number): void;
  /** Text was drawn or changed its place, so what is written beside it must follow. */
  drawn(): void;
  key(event: KeyboardEvent): void;
  /** Asked before moving forward a page. True keeps the page, because something else is shown. */
  forward(): boolean;
}

export interface BookView {
  /** Lies over the text and moves with it. The reader's notes are written on it. */
  readonly sheet: HTMLElement;
  /** The free height of the sheet, or null when it goes on for the whole book. */
  readonly room: number | null;
  /** Where a passage is on the sheet, or null when it is not drawn. */
  passage(at: Spot): Passage | null;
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
  /** The pointer, in the window. */
  pointerAt(): { x: number; y: number } | null;
  /** The text on screen that is nearest to a height in the window. A note on the page keeps its place by it. */
  textAt(y: number, side: Side): Spot | null;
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
  show(w, 'cho-mark', find(all.filter((h) => h.color !== BARE && !onPage(h))), 1); // A saved sentence stays yellow while cho talks about it.
}

export function makeSheet(): HTMLElement {
  const sheet = document.createElement('div');
  sheet.className = 'sheet';
  return sheet;
}

/** The boxes of the letters only. A range that holds a whole paragraph would also give the box of that paragraph. */
export function letterBoxes(range: Range): DOMRect[] {
  const doc = range.startContainer.ownerDocument!;
  const walker = doc.createTreeWalker(range.commonAncestorContainer, 4 /* SHOW_TEXT */);
  const boxes: DOMRect[] = [];
  for (let node: Node | null = walker.currentNode; node; node = walker.nextNode()) {
    if (node.nodeType !== 3 || !range.intersectsNode(node)) continue;
    const part = doc.createRange();
    part.setStart(node, node === range.startContainer ? range.startOffset : 0);
    part.setEnd(node, node === range.endContainer ? range.endOffset : (node as Text).data.length);
    boxes.push(...[...part.getClientRects()].filter((r) => r.width > 0.5 && r.height > 0));
  }
  return boxes;
}

/** Joins the boxes of words into lines. Raised numbers and bold words have boxes of their own height. */
export function toLines(boxes: Box[], origin: { x: number; y: number } = { x: 0, y: 0 }): (Line & Box)[] {
  const lines: Box[] = [];
  for (const { left, top, right, bottom } of boxes) {
    const middle = (top + bottom) / 2;
    const last = lines.at(-1);
    const same = last && ((middle > last.top && middle < last.bottom) || ((last.top + last.bottom) / 2 > top && (last.top + last.bottom) / 2 < bottom));
    // Two columns stand side by side, but no word stands so far from the next one.
    if (last && same && left < last.right + 60 && left > last.left - 60) {
      const taller = bottom - top > last.bottom - last.top;
      last.left = Math.min(last.left, left);
      last.right = Math.max(last.right, right);
      if (taller) [last.top, last.bottom] = [top, bottom];
    } else lines.push({ left, top, right, bottom });
  }
  return lines.map((l) => {
    const [left, right, top, bottom] = [l.left - origin.x, l.right - origin.x, l.top - origin.y, l.bottom - origin.y];
    const tall = bottom - top;
    return { left, right, top, bottom, base: top + tall * 0.77, middle: top + tall * 0.58, edge: right, start: left };
  });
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
