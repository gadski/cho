// Shows a PDF as a scrolling column of pages. Each page is one section of the book.
import * as pdfjs from 'pdfjs-dist/legacy/build/pdf.mjs';
import workerUrl from 'pdfjs-dist/legacy/build/pdf.worker.min.mjs?url';
import type { PageViewport, PDFDocumentProxy, PDFPageProxy, RenderTask } from 'pdfjs-dist';
import { pageLinks, pageText, paragraphs, resolveDest, type ContentsPage, linkedContents, type TextContent } from './pdf-text';
import { TextMap, type Span } from './anchors';
import { api, BOOK_URL, type Book, type Highlight, type OpenBook, type PdfIndex, type Pos } from './api';
import { MARGIN, placeColumn } from './design';
import { Pointer } from './pointer';
import { boxOf, flash, paint, type BookView, type Shown, type Spot, type ViewEvents } from './view';

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

const PAGE_WIDTH = 820;
const PAGE_GAP = 16;

async function load(book: string): Promise<PDFDocumentProxy> {
  const response = await fetch(`${BOOK_URL}/${book}/__file`);
  if (!response.ok) throw new Error('The PDF file is missing');
  const assets = new URL('/pdfjs/', location.href).href;
  return pdfjs.getDocument({
    data: await response.arrayBuffer(),
    cMapUrl: `${assets}cmaps/`,
    standardFontDataUrl: `${assets}standard_fonts/`,
    wasmUrl: `${assets}wasm/`,
    iccUrl: `${assets}iccs/`,
  }).promise;
}

/** Contents pages come first or, in some countries, last. */
const FRONT = 30;

/** Reads the text, contents and first page of a PDF so the core can store them. */
export async function readPdf(book: string, progress: (done: number) => void): Promise<PdfIndex> {
  const pdf = await load(book);
  try {
    const contents: TextContent[] = [];
    const linked: ContentsPage[] = [];
    for (let i = 0; i < pdf.numPages; i++) {
      const page = await pdf.getPage(i + 1);
      const content = await page.getTextContent();
      contents.push(content);
      if (i < FRONT || i >= pdf.numPages - FRONT) {
        const links = await pageLinks(page);
        if (links.filter((l) => l.dest).length >= 3) linked.push({ section: i, content, links });
      }
      progress((i + 1) / pdf.numPages);
    }
    const resolve = (dest: unknown) => resolveDest(pdf, dest, async (section) => contents[section]);
    let toc: PdfIndex['toc'] = [];
    type Outline = Awaited<ReturnType<PDFDocumentProxy['getOutline']>>;
    const walk = async (entries: Outline, depth: number) => {
      for (const entry of entries ?? []) {
        const to = await resolve(entry.dest);
        if (to && entry.title.trim()) toc.push({ depth, title: entry.title.trim(), ...to });
        await walk(entry.items, depth + 1);
      }
    };
    await walk(await pdf.getOutline(), 0);
    if (!toc.length) {
      // Take one unbroken run of pages: the contents, not footnotes elsewhere.
      const first = linked.filter((p, i) => p.section === linked[0].section + i);
      const last = linked.filter((p, i) => linked.at(-1)!.section - p.section === linked.length - 1 - i);
      toc = await linkedContents(first, resolve);
      if (!toc.length) toc = await linkedContents(last, resolve);
    }
    const info = (await pdf.getMetadata()).info as { Title?: string; Author?: string };
    return {
      title: info.Title ?? null, author: info.Author ?? null, pages: contents.map(pageText), toc,
      cover: await cover(await pdf.getPage(1)),
    };
  } finally {
    await pdf.loadingTask.destroy();
  }
}

async function cover(page: PDFPageProxy): Promise<string | null> {
  try {
    const viewport = page.getViewport({ scale: 400 / page.getViewport({ scale: 1 }).width });
    const canvas = document.createElement('canvas');
    canvas.width = viewport.width;
    canvas.height = viewport.height;
    await page.render({ canvas, viewport }).promise;
    return canvas.toDataURL('image/jpeg', 0.85).split(',')[1];
  } catch {
    return null;
  }
}

class Page {
  map: TextMap | null = null;
  private starts: number[] = [];
  private task: RenderTask | null = null;
  private ticket = 0;

  constructor(readonly index: number, readonly el: HTMLElement, private book: string) {}

  /** The paragraph around an offset. */
  block(offset: number): Span {
    const next = this.starts.findIndex((s) => s > offset);
    return { start: this.starts.at(next < 0 ? -1 : next - 1) ?? 0, end: next < 0 ? this.map!.length : this.starts[next] };
  }

  /** The stored text marks which hyphens at line ends are not part of the word. */
  private async markHyphens(layer: Element) {
    const text = await api.pdfText(this.book, this.index);
    let at = 0;
    const walker = document.createTreeWalker(layer, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null) {
      const stored = text.slice(at, at + n.data.length);
      at += n.data.length;
      if (stored !== n.data && stored.replace(/[\u00AD\u2011]/g, '-') === n.data.replace(/\u2010/g, '-')) n.data = stored;
    }
  }

  /** Links go over the text, without any text of their own, so offsets do not change. */
  private async addLinks(page: PDFPageProxy, pdf: PDFDocumentProxy, layer: Element, viewport: PageViewport, ticket: number) {
    const contents = new Map<number, Promise<TextContent>>();
    const content = (section: number) => {
      if (!contents.has(section)) contents.set(section, pdf.getPage(section + 1).then((p) => p.getTextContent()));
      return contents.get(section)!;
    };
    for (const link of await pageLinks(page)) {
      const to = link.dest ? await resolveDest(pdf, link.dest, content) : null;
      if (ticket !== this.ticket) return;
      if (!to && !link.url) continue;
      const [x1, y1] = viewport.convertToViewportPoint(link.rect[0], link.rect[1]);
      const [x2, y2] = viewport.convertToViewportPoint(link.rect[2], link.rect[3]);
      const a = document.createElement('a');
      a.dataset.href = to ? `#${to.section}:${to.offset}` : link.url;
      a.style.cssText = `left:${Math.min(x1, x2)}px;top:${Math.min(y1, y2)}px;width:${Math.abs(x2 - x1)}px;height:${Math.abs(y2 - y1)}px`;
      layer.append(a);
    }
  }

  async render(pdf: PDFDocumentProxy, width: number) {
    if (this.ticket) return;
    const ticket = (this.ticket = Date.now() + Math.random());
    const page = await pdf.getPage(this.index + 1);
    const base = page.getViewport({ scale: 1 });
    const viewport = page.getViewport({ scale: width / base.width });
    if (ticket !== this.ticket) return;
    this.el.style.height = `${viewport.height}px`;

    const canvas = document.createElement('canvas');
    const ratio = window.devicePixelRatio || 1;
    canvas.width = Math.floor(viewport.width * ratio);
    canvas.height = Math.floor(viewport.height * ratio);
    const layer = document.createElement('div');
    layer.className = 'textLayer';
    layer.style.setProperty('--total-scale-factor', String(viewport.scale));
    this.el.replaceChildren(canvas, layer);

    this.task = page.render({ canvas, viewport, transform: [ratio, 0, 0, ratio, 0, 0] });
    this.task.promise.catch(() => {}); // Rejects when cancelled.
    const content = await page.getTextContent();
    if (ticket !== this.ticket) return;
    await new pdfjs.TextLayer({ textContentSource: content, container: layer, viewport }).render();
    if (ticket !== this.ticket) return;
    for (const br of layer.querySelectorAll('br')) br.after('\n');
    await this.markHyphens(layer);
    if (ticket !== this.ticket) return;
    this.starts = paragraphs(content);
    this.map = new TextMap(layer);
    if (this.map.length !== pageText(content).length) {
      console.error(`Text offsets differ on PDF page ${this.index + 1}`);
    }
    void this.addLinks(page, pdf, layer, viewport, ticket).catch(console.error);
  }

  clear() {
    this.ticket = 0;
    this.task?.cancel();
    this.task = null;
    this.map = null;
    this.el.replaceChildren();
  }
}

export class PdfView implements BookView {
  private pdf: PDFDocumentProxy | null = null;
  private pages: Page[] = [];
  private highlights: Highlight[];
  private marked: Spot | null = null;
  private scroller = document.createElement('div');
  private width = 0;
  private left = 0;
  private margin: number | null = null;
  private pointer: Pointer;
  private anchor: Pos = { section: 0, offset: 0 };
  private ready: Promise<void>;
  /** Scroll events caused by the view itself are not the reader moving. */
  private quietUntil = 0;
  private settle: ReturnType<typeof setTimeout> | undefined;
  private resizer: ResizeObserver;
  private gone = false;

  constructor(
    private host: HTMLElement,
    private book: OpenBook,
    private style: Shown,
    private events: ViewEvents,
  ) {
    this.highlights = book.highlights;
    this.scroller.className = 'pdf';
    this.scroller.tabIndex = -1;
    host.append(this.scroller);
    this.ready = this.start();
    this.resizer = new ResizeObserver(() => void this.ready.then(() => this.resize()));
    this.resizer.observe(host);
    this.scroller.addEventListener('scroll', () => this.onScroll(), { passive: true });
    this.pointer = new Pointer({
      doc: document,
      events,
      highlights: () => this.highlights,
      root: this.scroller,
      oneLine: true,
      layerAt: (node) => {
        const page = node && this.pages.find((p) => p.map?.root.contains(node));
        return page ? { map: page.map!, section: page.index } : null;
      },
      blockAt: ({ section }, offset) => this.pages[section].block(offset),
      origin: () => ({ x: 0, y: 0 }),
      blank: () => events.select(null),
    });
  }

  private async start() {
    const pdf = await load(this.book.book.id);
    if (this.gone) return void pdf.loadingTask.destroy();
    this.pdf = pdf;
    this.fit();
    // Most PDFs have one page size; the others correct themselves when drawn.
    const first = (await pdf.getPage(1)).getViewport({ scale: 1 });
    for (let i = 0; i < pdf.numPages; i++) {
      const el = document.createElement('div');
      el.className = 'pdf-page';
      el.style.width = `${this.width}px`;
      el.style.marginLeft = `${this.left}px`;
      el.style.height = `${(this.width * first.height) / first.width}px`;
      this.pages.push(new Page(i, el, this.book.book.id));
    }
    this.scroller.append(...this.pages.map((p) => p.el));
  }

  private fit() {
    const room = this.host.clientWidth;
    // Shrink the page a little rather than lose the margin next to it.
    const base = room - MARGIN >= 560 ? Math.min(PAGE_WIDTH, room - MARGIN - 80) : room - 48;
    this.width = Math.round(base * this.style.zoom);
    const place = placeColumn(room, this.width);
    this.left = Math.max(24, place.margin ? place.left : Math.floor((room - this.width) / 2));
    this.margin = place.margin ? this.left + this.width : null;
  }

  async goTo(pos: Pos, mark?: Span) {
    await this.ready;
    if (this.gone || !this.pages.length) return;
    this.anchor = { section: Math.min(pos.section, this.pages.length - 1), offset: pos.offset };
    await this.restore();
    if (mark) flash(window, this.pages[this.anchor.section].map?.range(mark) ?? null);
    this.report(true);
    this.scroller.focus({ preventScroll: true });
  }

  /** Scrolls to the anchor. Pages above may change height as they draw, so it settles twice. */
  private async restore() {
    const page = this.pages[this.anchor.section];
    for (let pass = 0; pass < 2; pass++) {
      this.quietUntil = performance.now() + 250;
      this.scroller.scrollTop = page.el.offsetTop - PAGE_GAP;
      await this.draw();
    }
    const box = this.anchor.offset > 0 ? page.map?.rect(this.anchor.offset) : null;
    if (box) {
      this.quietUntil = performance.now() + 250;
      this.scroller.scrollTop += box.top - this.scroller.getBoundingClientRect().top - 48;
      await this.draw();
    }
  }

  private async resize() {
    const { width: old, left } = this;
    if (this.gone || !this.pages.length) return;
    this.fit();
    if (this.width === old && this.left === left) return;
    const ratio = this.width / old;
    // The pages are drawn anew, which ends a selection. One in a text field stays.
    if (this.scroller.contains(document.getSelection()?.anchorNode ?? null)) document.getSelection()!.removeAllRanges();
    this.events.select(null);
    for (const p of this.pages) {
      p.clear();
      p.el.style.width = `${this.width}px`;
      p.el.style.marginLeft = `${this.left}px`;
      p.el.style.height = `${p.el.offsetHeight * ratio}px`;
    }
    await this.restore();
    this.report(false);
  }

  /** Draws the pages near the viewport and frees the rest. */
  private async draw() {
    const top = this.scroller.scrollTop;
    const height = this.scroller.clientHeight;
    const near = this.pages.filter((p) => {
      const at = p.el.offsetTop;
      const visible = at + p.el.offsetHeight > top - height && at < top + 2 * height;
      if (!visible) p.clear();
      return visible;
    });
    await Promise.all(near.map((p) => p.render(this.pdf!, this.width)));
    this.paint();
  }

  private paint() {
    paint(window, this.pages.flatMap((p) => (p.map ? [{ map: p.map, section: p.index }] : [])), this.highlights, this.marked);
  }

  /** The page that fills most of the window. */
  private main(): Page {
    const top = this.scroller.scrollTop;
    const bottom = top + this.scroller.clientHeight;
    const shown = (p: Page) => Math.min(bottom, p.el.offsetTop + p.el.offsetHeight) - Math.max(top, p.el.offsetTop);
    return this.pages.reduce((best, p) => (shown(p) > shown(best) ? p : best));
  }

  private report(moved: boolean) {
    const page = moved ? this.pages[this.anchor.section] : this.main();
    this.events.place(
      {
        section: page.index,
        start: moved ? this.anchor.offset : 0,
        end: this.book.sections[page.index]?.len ?? 0,
        page: page.index + 1, pages: this.pages.length,
        margin: this.margin === null ? null : this.host.getBoundingClientRect().left + this.margin,
      },
      moved,
    );
  }

  private onScroll() {
    void this.draw();
    if (performance.now() < this.quietUntil) return;
    clearTimeout(this.settle);
    this.settle = setTimeout(() => {
      if (this.gone) return;
      const page = this.main();
      this.anchor = { section: page.index, offset: this.topOffset(page) };
      this.report(true);
    }, 200);
  }

  /** First text offset on a page that is not scrolled out above the window. */
  private topOffset(page: Page): number {
    if (!page.map) return 0;
    const top = this.scroller.getBoundingClientRect().top;
    if (page.el.getBoundingClientRect().top >= top - 4) return 0;
    const node = page.map.nodes.find((n) => n.parentElement!.getBoundingClientRect().top >= top && n.data.trim());
    return node ? page.map.offset(node, 0) : 0;
  }

  next() { if (!this.events.forward()) this.scroller.scrollBy({ top: this.scroller.clientHeight * 0.9, behavior: 'smooth' }); }
  prev() { this.scroller.scrollBy({ top: -this.scroller.clientHeight * 0.9, behavior: 'smooth' }); }

  setHighlights(all: Highlight[]) {
    this.highlights = all;
    this.paint();
  }

  setStyle(style: Shown) {
    const zoomed = style.zoom !== this.style.zoom;
    this.style = style;
    if (zoomed) void this.ready.then(() => this.resize());
  }

  selectAtPointer() { return this.pointer.selectAtPointer(); }

  clearSelection() {
    document.getSelection()?.removeAllRanges();
    this.pointer.report();
  }

  boxOf(at: Spot) {
    return boxOf(this.pages[at.section]?.map?.range(at) ?? null, { x: 0, y: 0 });
  }

  mark(at: Spot | null) {
    this.marked = at;
    this.paint();
  }

  destroy() {
    this.gone = true;
    clearTimeout(this.settle);
    this.resizer.disconnect();
    for (const p of this.pages) p.clear();
    this.host.replaceChildren();
    this.pointer.destroy();
    CSS.highlights.clear();
    void this.pdf?.loadingTask.destroy();
  }
}

/** Stores the text of a PDF if the core does not have it yet. */
export async function ensureIndexed(book: Book, progress: (done: number) => void): Promise<void> {
  if (!book.indexed) await api.indexPdf(book.id, await readPdf(book.id, progress));
}
