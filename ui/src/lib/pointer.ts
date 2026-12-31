// Selecting text and clicking on it, shared by the EPUB and PDF views.
//
// One click selects the sentence, a double click the word, and a drag exactly what it covers.
import { joinLines, sentences, type Span, type TextMap } from './anchors';
import { onPage, type Highlight, type Side } from './api';
import { boxOf, type Box, type Layer, type ViewEvents } from './view';

interface Options {
  doc: Document;
  events: ViewEvents;
  highlights: () => Highlight[];
  /** Clicks outside this element belong to menus and are ignored. */
  root: Element;
  layerAt: (node: Node | null) => Layer | null;
  /** Text around an offset that a sentence cannot leave, such as its paragraph. */
  blockAt: (layer: Layer, offset: number) => Span;
  /** Position of the document's viewport in the window. */
  origin: () => { x: number; y: number };
  /** Lines only show where the printed page ended, as in a PDF, so copied text leaves them out. */
  oneLine?: boolean;
  /** The margin at a place in the window of the document. Null over the text. */
  marginAt: (x: number) => Side | null;
  /** A click that hit neither text, a highlight nor a link. */
  blank: (x: number, y: number) => void;
}

export class Pointer {
  private at: { x: number; y: number } | null = null;
  /** What was selected when the button went down on the page, because that clears it. */
  private before: (Span & { section: number }) | null = null;
  private shown: (Span & { section: number }) | null = null;
  private stop = new AbortController();

  constructor(private o: Options) {
    const on = <K extends keyof DocumentEventMap>(name: K, run: (e: DocumentEventMap[K]) => void) =>
      o.doc.addEventListener(name, run, { signal: this.stop.signal });
    on('pointermove', (e) => (this.at = { x: e.clientX, y: e.clientY }));
    on('pointerdown', (e) => {
      if (!this.inBook(e.target)) return;
      this.before = this.shown;
      // Browsers do not start a drag or pick a word inside text that is already selected.
      if (e.button === 0 && !e.shiftKey) o.doc.getSelection()?.removeAllRanges();
      this.show(null);
    });
    on('click', (e) => this.inBook(e.target) && this.click(e));
    // A drag that ends outside the element where it began gives no click.
    on('pointerup', (e) => this.inBook(e.target) && setTimeout(() => {
      if (!this.shown && !o.doc.getSelection()?.isCollapsed) this.report();
    }));
    on('keyup', (e) => e.shiftKey && !(e.target as Element).matches?.('input, textarea') && this.report());
    // Browsers answer a double click beside the text by selecting the nearest word.
    on('mousedown', (e) => e.detail > 1 && this.margin(e) && e.preventDefault());
    on('dblclick', (e) => {
      const side = this.margin(e);
      if (side) o.events.margin(side, e.clientY + o.origin().y);
    });
    on('dragstart', (e) => e.preventDefault());
    on('copy', (e) => {
      const text = joinLines(o.doc.getSelection()?.toString() ?? '');
      if (!this.shown || !text || !e.clipboardData) return;
      e.clipboardData.setData('text/plain', o.oneLine ? text.replace(/\s+/g, ' ').trim() : text);
      e.preventDefault();
    });
  }

  destroy() {
    this.stop.abort();
  }

  /** Notes lie over the page but take their own clicks. */
  private inBook = (target: EventTarget | null) =>
    this.o.root.contains(target as Node | null) && !(target as Element).closest?.('.sheet');

  private margin(e: MouseEvent): Side | null {
    return this.inBook(e.target) && !this.offsetAt(e.clientX, e.clientY) ? this.o.marginAt(e.clientX) : null;
  }

  /** The pointer in the window, once it has moved over the book. */
  place() {
    const { x, y } = this.o.origin();
    return this.at && { x: this.at.x + x, y: this.at.y + y };
  }

  private click(e: MouseEvent) {
    const target = e.target as Element;
    const link = target.closest?.('a[data-href]');
    const layer = this.o.layerAt(target);
    if (link && layer) {
      e.preventDefault();
      return this.o.events.link(link.getAttribute('data-href')!, layer.section);
    }
    if (!this.o.doc.getSelection()?.isCollapsed) return this.report();
    if (e.detail > 1) return;
    const hit = layer && this.hit(layer, e.clientX, e.clientY);
    if (hit) return this.o.events.highlight(hit.id, boxOf(layer.map.range(hit), this.o.origin())!);
    const found = this.offsetAt(e.clientX, e.clientY);
    if (!found) return this.o.blank(e.clientX, e.clientY);
    const old = this.before;
    if (old && old.section === found.layer.section && old.start <= found.offset && found.offset < old.end) return;
    this.selectSentence(found);
  }

  selectAtPointer(): boolean {
    const found = this.at && this.offsetAt(this.at.x, this.at.y);
    if (found) this.selectSentence(found);
    return !!found && !!this.shown;
  }

  private selectSentence({ layer, offset }: { layer: Layer; offset: number }) {
    const lang = this.o.doc.documentElement.lang || undefined;
    const span = sentences(layer.map, { start: offset, end: offset + 1 }, this.o.blockAt(layer, offset), lang);
    const range = layer.map.range(span);
    if (!range) return;
    const selection = this.o.doc.getSelection()!;
    selection.removeAllRanges();
    selection.addRange(range);
    this.report();
  }

  /** The character drawn at a point. Null in margins and between paragraphs. */
  private offsetAt(x: number, y: number): { layer: Layer; offset: number } | null {
    const caret = this.o.doc.caretRangeFromPoint(x, y);
    const layer = this.o.layerAt(caret?.startContainer ?? null);
    if (!caret || !layer) return null;
    const near = layer.map.offset(caret.startContainer, caret.startOffset);
    for (const offset of [near, near - 1]) {
      const range = offset >= 0 ? layer.map.range({ start: offset, end: offset + 1 }) : null;
      const inside = (r: DOMRect) => r.width > 0 && x >= r.left - 2 && x <= r.right + 2 && y >= r.top - 4 && y <= r.bottom + 4;
      if (range && [...range.getClientRects()].some(inside)) return { layer, offset };
    }
    return null;
  }

  private hit({ map, section }: Layer, x: number, y: number) {
    const inside = (r: DOMRect) => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
    return this.o.highlights().filter(
      (h) => h.section === section && !onPage(h) && [...(map.range(h)?.getClientRects() ?? [])].some(inside),
    ).at(-1);
  }

  /** Call after the layout changed, so menus follow the selection. */
  refresh() {
    if (this.shown) this.report();
  }

  /** Tells the reader what is selected now. A selection stays in the layer where it starts. */
  report() {
    const selection = this.o.doc.getSelection();
    if (!selection?.rangeCount || selection.isCollapsed) return this.show(null);
    const range = selection.getRangeAt(0);
    const layer = this.o.layerAt(range.startContainer);
    if (!layer) return this.show(null);
    const { map, section } = layer;
    const span = map.span(range);
    if (this.o.layerAt(range.endContainer)?.section !== section && !map.root.contains(range.endContainer)) span.end = map.length;
    const text = joinLines(map.text(span)).trim();
    const exact = map.range(span);
    if (!text || !exact) return this.show(null);
    this.show({ ...span, section }, text, boxOf(exact, this.o.origin()) ?? undefined);
  }

  private show(span: (Span & { section: number }) | null, text = '', box?: Box) {
    this.shown = span;
    this.o.events.select(span && box ? { ...span, text, box } : null);
  }
}

const BLOCKS = 'p, li, blockquote, h1, h2, h3, h4, h5, h6, dd, dt, td, th, figcaption, pre, div, section';

export function blockSpan(map: TextMap, offset: number): Span {
  const parent = map.range({ start: offset, end: offset + 1 })?.startContainer.parentElement;
  const block = parent?.closest(BLOCKS);
  const range = map.root.ownerDocument.createRange();
  range.selectNodeContents(block && map.root.contains(block) ? block : map.root);
  return map.span(range);
}
