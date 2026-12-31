// Shows a PDF as a scrolling column of pages. Each page is one section of the book.
import * as pdfjs from 'pdfjs-dist/legacy/build/pdf.mjs';
import workerUrl from 'pdfjs-dist/legacy/build/pdf.worker.min.mjs?url';
import type { PageViewport, PDFDocumentProxy, PDFPageProxy, RenderTask } from 'pdfjs-dist';
import { linkedContents, pageLinks, pageText, paragraphs, resolveDest, sketch, type ContentsPage, type TextContent } from './pdf-text';
import { readArt } from './pdf-art';
import { readable, readLayout, type Figure, type PageInput, type Rect } from './pdf-layout';
import { PageMap, TextMap, type Span } from './anchors';
import { api, BOOK_URL, type Book, type Highlight, type OpenBook, type PdfIndex, type Pos, type Side } from './api';
import { EDGE, MARGIN, placeColumn, THEMES, type Theme } from './design';
import { Pointer } from './pointer';
import { boxOf, flash, letterBoxes, makeSheet, paint, toLines, type BookView, type Layer, type Passage, type Shown, type Spot, type ViewEvents } from './view';

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

const PAGE_WIDTH = 820;
const PAGE_GAP = 16;

async function load(book: string, fontNames = false): Promise<PDFDocumentProxy> {
  const response = await fetch(`${BOOK_URL}/${book}/__file`);
  if (!response.ok) throw new Error('The PDF file is missing');
  const assets = new URL('/pdfjs/', location.href).href;
  return pdfjs.getDocument({
    data: await response.arrayBuffer(),
    cMapUrl: `${assets}cmaps/`,
    standardFontDataUrl: `${assets}standard_fonts/`,
    wasmUrl: `${assets}wasm/`,
    iccUrl: `${assets}iccs/`,
    fontExtraProperties: fontNames,
  }).promise;
}

/** Contents pages come first or, in some countries, last. */
const FRONT = 30;

/** Reads the text, contents, layout and first page of a PDF so the core can store them. */
async function readPdf(book: string, progress: (done: number) => void): Promise<PdfIndex> {
  const pdf = await load(book, true);
  try {
    const contents: TextContent[] = [];
    const input: PageInput[] = [];
    for (let i = 0; i < pdf.numPages; i++) {
      const page = await pdf.getPage(i + 1);
      const content = await page.getTextContent();
      contents.push(content);
      const art = await readArt(page, Object.keys(content.styles), pdfjs.OPS);
      input.push({ content, view: page.view as Rect, ...art, links: (await pageLinks(page)).map((l) => ({ ...l, to: null })) });
      page.cleanup();
      progress(((i + 1) / pdf.numPages) * 0.95);
    }
    const resolve = (dest: unknown) => resolveDest(pdf, dest, async (section) => contents[section]);
    for (const page of input) for (const link of page.links) link.to = link.dest ? await resolve(link.dest) : null;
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
      const linked: ContentsPage[] = input
        .map(({ content, links }, section) => ({ section, content, links }))
        .filter((p) => (p.section < FRONT || p.section >= pdf.numPages - FRONT) && p.links.filter((l) => l.dest).length >= 3);
      // Take one unbroken run of pages: the contents, not footnotes elsewhere.
      const first = linked.filter((p, i) => p.section === linked[0].section + i);
      const last = linked.filter((p, i) => linked.at(-1)!.section - p.section === linked.length - 1 - i);
      toc = await linkedContents(first, resolve);
      if (!toc.length) toc = await linkedContents(last, resolve);
    }
    const pages = contents.map(pageText);
    let layout: PdfIndex['layout'] = null;
    try {
      const { figures, ...found } = readLayout(input, pages, toc);
      if (readable(input, pages, found)) {
        await cutFigures(pdf, book, figures);
        layout = found;
      }
    } catch (e) {
      // The pages themselves can still be read.
      console.error(e);
    }
    const info = (await pdf.getMetadata()).info as { Title?: string; Author?: string };
    return {
      title: info.Title ?? null, author: info.Author ?? null, pages, toc,
      cover: await cover(await pdf.getPage(1)), layout,
    };
  } finally {
    await pdf.loadingTask.destroy();
  }
}

/** Saves pictures, drawings and formulas as they are printed. */
async function cutFigures(pdf: PDFDocumentProxy, book: string, figures: Figure[]) {
  const pages = new Map<number, Figure[]>();
  for (const f of figures) pages.set(f.page, [...(pages.get(f.page) ?? []), f]);
  for (const [index, list] of pages) {
    const page = await pdf.getPage(index + 1);
    const viewport = page.getViewport({ scale: 3 });
    const canvas = document.createElement('canvas');
    [canvas.width, canvas.height] = [viewport.width, viewport.height];
    await page.render({ canvas, viewport }).promise;
    for (const { name, rect, ink } of list) {
      const [left, top, width, height] = onScreen(viewport, rect, 2);
      if (width < 1 || height < 1) continue;
      const part = copyOf(canvas, left, top, width, height);
      if (ink) clearPaper(part);
      await api.addPdfImage(book, name, part.toDataURL('image/png').split(',')[1]);
    }
    page.cleanup();
  }
}

/** Left, top, width and height of a box of the page in a viewport. */
function onScreen(viewport: PageViewport, rect: Rect, margin = 0): [number, number, number, number] {
  const [x1, y1] = viewport.convertToViewportPoint(rect[0], rect[1]);
  const [x2, y2] = viewport.convertToViewportPoint(rect[2], rect[3]);
  const [left, top] = [Math.max(0, Math.min(x1, x2) - margin), Math.max(0, Math.min(y1, y2) - margin)];
  return [
    Math.floor(left), Math.floor(top),
    Math.ceil(Math.min(viewport.width, Math.max(x1, x2) + margin) - left), Math.ceil(Math.min(viewport.height, Math.max(y1, y2) + margin) - top),
  ];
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

const copyOf = (from: HTMLCanvasElement, left = 0, top = 0, width = from.width, height = from.height) => {
  const to = document.createElement('canvas');
  [to.width, to.height] = [width, height];
  to.getContext('2d')!.drawImage(from, left, top, width, height, 0, 0, width, height);
  return to;
};

/** Makes the white of a drawing see-through, so it stands on a page of any colour. */
function clearPaper(canvas: HTMLCanvasElement) {
  const c = canvas.getContext('2d')!;
  const image = c.getImageData(0, 0, canvas.width, canvas.height);
  const d = image.data;
  for (let i = 0; i < d.length; i += 4) {
    const alpha = 255 - Math.min(d[i], d[i + 1], d[i + 2]);
    for (let k = i; k < i + 3; k++) d[k] = alpha ? 255 - ((255 - d[k]) * 255) / alpha : 255;
    d[i + 3] = alpha;
  }
  c.putImageData(image, 0, 0);
}

/** Gives a drawn page the colours of the theme. Its pictures keep their own. */
function tint(canvas: HTMLCanvasElement, theme: Theme, pictures: [number, number, number, number][]) {
  const c = canvas.getContext('2d')!;
  const kept = pictures.map(([left, top, width, height]) => ({ left, top, part: copyOf(canvas, left, top, width, height) }));
  const { page, ink } = THEMES[theme];
  c.setTransform(1, 0, 0, 1, 0, 0);
  const fill = (how: GlobalCompositeOperation, colour: string) => {
    c.globalCompositeOperation = how;
    c.fillStyle = colour;
    c.fillRect(0, 0, canvas.width, canvas.height);
  };
  if (theme === 'dark') {
    // Light becomes dark while colours stay the colour they are, and then black and white
    // become the page and the ink.
    const printed = copyOf(canvas);
    fill('difference', '#fff');
    const inverted = copyOf(canvas);
    c.globalCompositeOperation = 'source-over';
    c.drawImage(printed, 0, 0);
    c.globalCompositeOperation = 'luminosity';
    c.drawImage(inverted, 0, 0);
    const part = (hex: string, i: number) => parseInt(hex.slice(1 + 2 * i, 3 + 2 * i), 16);
    fill('multiply', `rgb(${[0, 1, 2].map((i) => part(ink, i) - part(page, i)).join(' ')})`);
    fill('lighter', page);
  } else fill('multiply', page);
  c.globalCompositeOperation = 'source-over';
  for (const { left, top, part } of kept) c.drawImage(part, left, top);
}

class Page {
  /** The text of the page as printed. */
  map: TextMap | null = null;
  /** The same text as parts of the book. */
  layers: { map: PageMap; section: number }[] = [];
  private starts: number[] = [];
  private task: RenderTask | null = null;
  private ticket = 0;

  constructor(readonly index: number, readonly el: HTMLElement, private book: OpenBook['book']) {}

  /** The paragraph around an offset in one of the layers. */
  block(layer: Layer, offset: number): Span {
    if (this.book.reflowed) return (layer.map as PageMap).block(offset);
    const next = this.starts.findIndex((s) => s > offset);
    return { start: this.starts.at(next < 0 ? -1 : next - 1) ?? 0, end: next < 0 ? this.map!.length : this.starts[next] };
  }

  layerAt(node: Node): Layer | null {
    if (!this.map?.root.contains(node)) return null;
    const start = this.map.offset(node, 0);
    const end = start + Math.max(1, node.nodeType === 3 ? (node as Text).data.length : (node.textContent ?? '').length);
    return this.layers.find((l) => l.map.holds({ start, end })) ?? null;
  }

  /** The stored text marks which hyphens at line ends are not part of the word. */
  private markHyphens(layer: Element, text: string) {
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
      a.dataset.href = to ? `#p${to.section}:${to.offset}` : link.url;
      a.style.cssText = `left:${Math.min(x1, x2)}px;top:${Math.min(y1, y2)}px;width:${Math.abs(x2 - x1)}px;height:${Math.abs(y2 - y1)}px`;
      layer.append(a);
    }
  }

  async render(pdf: PDFDocumentProxy, width: number, theme: Theme) {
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
    canvas.style.visibility = 'hidden';
    const drawn = Promise.all([this.task.promise, readArt(page, [], pdfjs.OPS)]).then(([, { pictures }]) => {
      const size = ({ width: w, height: h }: PageViewport) => w * h;
      const large = page.getViewport({ scale: viewport.scale * ratio });
      // A picture as large as the page is a scan, and its paper changes colour like any other.
      const photos = pictures.map((r) => onScreen(large, r)).filter(([, , w, h]) => w > 0 && h > 0 && w * h < size(large) * 0.85);
      tint(canvas, theme, photos);
      canvas.style.visibility = '';
    });
    drawn.catch(() => {}); // Rejects when cancelled.
    const [content, stored] = await Promise.all([page.getTextContent(), api.pdfPage(this.book.id, this.index)]);
    if (ticket !== this.ticket) return;
    await new pdfjs.TextLayer({ textContentSource: content, container: layer, viewport }).render();
    if (ticket !== this.ticket) return;
    for (const br of layer.querySelectorAll('br')) br.after('\n');
    this.markHyphens(layer, stored.text);
    this.starts = paragraphs(content);
    this.map = new TextMap(layer);
    if (this.map.length !== pageText(content).length) {
      console.error(`Text offsets differ on PDF page ${this.index + 1}`);
    }
    this.layers = stored.places.map((p) => ({ map: new PageMap(this.map!, p), section: p.section }));
    void this.addLinks(page, pdf, layer, viewport, ticket).catch(console.error);
  }

  clear() {
    this.ticket = 0;
    this.task?.cancel();
    this.task = null;
    this.map = null;
    this.layers = [];
    this.el.replaceChildren();
  }
}

export class PdfView implements BookView {
  readonly sheet = makeSheet();
  readonly room = null;
  private pdf: PDFDocumentProxy | null = null;
  private pages: Page[] = [];
  private highlights: Highlight[];
  private marked: Spot | null = null;
  private scroller = document.createElement('div');
  private width = 0;
  private left = 0;
  private margin: number | null = null;
  private pointer: Pointer;
  /** A page and an offset on it. */
  private anchor = { page: 0, at: 0 };
  private last: Pos = { section: 0, offset: 0 };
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
        return page ? page.layerAt(node) : null;
      },
      blockAt: (layer, offset) => this.pages.find((p) => p.map?.root === layer.map.root)!.block(layer, offset),
      origin: () => ({ x: 0, y: 0 }),
      // The white edges of the page count too.
      marginAt: (x) => {
        const share = (x + this.scroller.scrollLeft - this.host.getBoundingClientRect().left - this.left) / this.width;
        return share < 0.12 ? 'left' : share > 0.88 ? 'right' : null;
      },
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
      this.pages.push(new Page(i, el, this.book.book));
    }
    this.scroller.append(...this.pages.map((p) => p.el), this.sheet);
  }

  private fit() {
    const room = this.host.clientWidth;
    // Shrink the page a little rather than lose the margin next to it.
    const base = room - MARGIN >= 560 ? Math.min(PAGE_WIDTH, room - MARGIN - 80) : room - 2 * EDGE;
    this.width = Math.round(base * this.style.zoom);
    const place = placeColumn(room, this.width);
    this.left = Math.max(24, place.margin ? place.left : Math.floor((room - this.width) / 2));
    this.margin = place.margin ? this.left + this.width : null;
  }

  async goTo(pos: Pos, mark?: Span) {
    await this.ready;
    if (this.gone || !this.pages.length) return;
    const [page, at] = (await api.pdfWhere(this.book.book.id, pos)) ?? [0, 0];
    if (this.gone) return;
    this.last = pos;
    // The first letters of a page mean its top, with the margin.
    this.anchor = { page: Math.min(page, this.pages.length - 1), at };
    await this.restore();
    if (mark) flash(window, this.layer(pos.section, mark)?.map.range(mark) ?? null);
    this.report(true);
    this.scroller.focus({ preventScroll: true });
  }

  /** Scrolls to the anchor. Pages above may change height as they draw, so it settles twice. */
  private async restore() {
    const page = this.pages[this.anchor.page];
    for (let pass = 0; pass < 2; pass++) {
      this.quietUntil = performance.now() + 250;
      this.scroller.scrollTop = page.el.offsetTop - PAGE_GAP;
      await this.draw();
    }
    const box = this.anchor.at > 60 ? page.map?.rect(this.anchor.at) : null;
    if (box) {
      this.quietUntil = performance.now() + 250;
      this.scroller.scrollTop += box.top - this.scroller.getBoundingClientRect().top - 48;
      await this.draw();
    }
  }

  private async resize(always = false) {
    const { width: old, left } = this;
    if (this.gone || !this.pages.length) return;
    this.fit();
    if (!always && this.width === old && this.left === left) return;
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
    await Promise.all(near.map((p) => p.render(this.pdf!, this.width, this.style.theme)));
    this.paint();
    if (!this.gone) this.events.drawn();
  }

  private paint() {
    paint(window, this.pages.flatMap((p) => p.layers), this.highlights, this.marked);
  }

  /** The drawn layer that has some of a stretch of text. */
  private layer(section: number, span: Span): Layer | undefined {
    return this.pages.flatMap((p) => p.layers).find((l) => l.section === section && l.map.range(span));
  }

  /** The page that fills most of the window. */
  private main(): Page {
    const top = this.scroller.scrollTop;
    const bottom = top + this.scroller.clientHeight;
    const shown = (p: Page) => Math.min(bottom, p.el.offsetTop + p.el.offsetHeight) - Math.max(top, p.el.offsetTop);
    return this.pages.reduce((best, p) => (shown(p) > shown(best) ? p : best));
  }

  private report(moved: boolean) {
    const page = moved ? this.pages[this.anchor.page] : this.main();
    const at = moved ? this.anchor.at : 0;
    const spots = page.layers.map(({ map, section }) => ({ section, start: map.toBook(0), end: map.length }));
    // The part the anchor is in comes first: what the reader sees at the top.
    const first = Math.max(0, page.layers.findIndex(({ map }) => map.holds({ start: at, end: Infinity })));
    const here = spots[first] ?? { ...this.last, start: this.last.offset, end: this.last.offset };
    const start = Math.min(here.end, page.layers[first]?.map.toBook(at) ?? here.start);
    this.last = { section: here.section, offset: start };
    this.events.place(
      {
        section: here.section, start, end: here.end, rest: spots.filter((_, i) => i !== first),
        page: page.index + 1, pages: this.pages.length,
        first: this.scroller.scrollTop < 2,
        last: this.scroller.scrollTop + this.scroller.clientHeight > this.scroller.scrollHeight - 2,
        margin: this.margin === null ? null : this.host.getBoundingClientRect().left + this.margin,
        before: this.host.getBoundingClientRect().left + this.left,
        gutter: this.host.clientWidth - this.left - this.width >= EDGE,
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
      this.anchor = { page: page.index, at: this.topOffset(page) };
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
  wheel(e: WheelEvent) { this.scroller.scrollBy(e.deltaX, e.deltaY); }

  setHighlights(all: Highlight[]) {
    this.highlights = all;
    this.paint();
  }

  setStyle(style: Shown) {
    const { zoom, theme } = this.style;
    this.style = style;
    if (zoom !== style.zoom || theme !== style.theme) void this.ready.then(() => this.resize(true));
  }

  selectAtPointer() { return this.pointer.selectAtPointer(); }

  clearSelection() {
    document.getSelection()?.removeAllRanges();
    this.pointer.report();
  }

  boxOf(at: Spot) {
    return boxOf(this.layer(at.section, at)?.map.range(at) ?? null, { x: 0, y: 0 });
  }

  pointerAt() { return this.pointer.place(); }

  textAt(y: number, side: Side): Spot | null {
    let best: { page: Page; node: Text; far: number } | null = null;
    for (const page of this.pages) {
      for (const node of page.map?.nodes ?? []) {
        if (!node.data.trim()) continue;
        const box = node.parentElement!.getBoundingClientRect();
        // Of two columns, the one beside the note.
        const aside = side === 'left' ? box.left - this.left : this.left + this.width - box.right;
        const far = Math.abs((box.top + box.bottom) / 2 - y) + aside / 100;
        if (!best || far < best.far) best = { page, node, far };
      }
    }
    const layer = best?.page.layerAt(best.node);
    if (!best || !layer) return null;
    const start = layer.map.offset(best.node, 0);
    return { section: layer.section, start, end: Math.min(layer.map.length, start + Math.min(60, best.node.data.length)) };
  }

  passage(at: Spot): Passage | null {
    const origin = this.sheet.getBoundingClientRect();
    const lines: Passage['lines'] = [];
    let begins = false;
    for (const page of this.pages) {
      for (const { map, section } of page.layers) {
        const range = section === at.section ? map.range(at) : null;
        if (!range) continue;
        begins ||= map.toBook(0) <= at.start;
        const found = toLines(letterBoxes(range), origin);
        const words = [...page.map!.root.querySelectorAll('span')].map((w) => w.getBoundingClientRect()).sort((a, b) => a.left - b.left);
        for (const line of found) {
          const y = line.middle + origin.y;
          for (const w of words) {
            if (!w.width || w.top > y || w.bottom < y || w.right - origin.x <= line.edge) continue;
            // Another column stands between the sentence and the margin. An arrow must not point at that one.
            line.edge = w.left - origin.x > line.edge + 24 ? Infinity : w.right - origin.x;
          }
          for (const w of words.toReversed()) {
            if (!w.width || w.top > y || w.bottom < y || w.left - origin.x >= line.start) continue;
            line.start = w.right - origin.x < line.start - 24 ? -Infinity : w.left - origin.x;
          }
        }
        lines.push(...found);
      }
    }
    return lines.length ? { lines, begins } : null;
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

/** How the words stand on some pages, for the assistant. */
export async function sketchPages(book: string, pages: number[]): Promise<Record<number, string>> {
  const pdf = await load(book);
  try {
    const out: Record<number, string> = {};
    for (const p of pages) out[p] = sketch(await (await pdf.getPage(p + 1)).getTextContent());
    return out;
  } finally {
    await pdf.loadingTask.destroy();
  }
}
