// Shows one EPUB section at a time in an iframe, split into pages with CSS columns.
import { TextMap, type Span } from './anchors';
import { api, type Highlight, type OpenBook, type Pos, type Section } from './api';
import { BOOK_FONT, BOOK_FONT_FACES, placeColumn, SIZES, themeCss } from './design';
import { blockSpan, Pointer } from './pointer';
import { boxOf, flash, letterBoxes, makeSheet, paint, toLines, type BookView, type Passage, type Shown, type Spot, type ViewEvents } from './view';

const GAP = 64;
const TOP = 20;
const BOTTOM = 8;

interface Loaded {
  section: number; frame: HTMLIFrameElement; doc: Document; win: Window;
  flow: HTMLElement; map: TextMap; pointer: Pointer;
}
type Target = { offset: number } | 'end';

export class EpubView implements BookView {
  readonly sheet = makeSheet();
  private current: Loaded | null = null;
  private highlights: Highlight[];
  private marked: Spot | null = null;
  private page = 0;
  private pages = 1;
  private pitch = 1;
  /** Left edge of the free margin inside the host, if there is one. */
  private margin: number | null = null;
  /** Left edge of the text inside the host. */
  private before = 0;
  /** The place the reader chose. Layout changes keep it, so resizing never drifts. */
  private anchor = 0;
  private load = 0;
  private cache = new Map<number, Promise<Section>>();
  private swipe = { sum: 0, last: 0, locked: false };
  private resizer: ResizeObserver;

  constructor(
    private host: HTMLElement,
    private book: OpenBook,
    private style: Shown,
    private events: ViewEvents,
  ) {
    this.highlights = book.highlights;
    host.append(this.sheet);
    this.sheet.addEventListener('wheel', (e) => this.wheel(e), { passive: true });
    this.resizer = new ResizeObserver(() => this.relayout());
    this.resizer.observe(host);
  }

  async goTo(pos: Pos, mark?: Span) {
    const section = Math.min(Math.max(pos.section, 0), this.book.sections.length - 1);
    if (!(await this.show(section, { offset: pos.offset })) || !mark || !this.current) return;
    flash(this.current.win, this.current.map.range(mark));
  }

  next() {
    if (!this.current || this.events.forward()) return;
    if (this.page + 1 < this.pages) this.turn(this.page + 1);
    else if (this.current.section + 1 < this.book.sections.length) void this.show(this.current.section + 1, { offset: 0 });
  }

  prev() {
    if (!this.current) return;
    if (this.page > 0) this.turn(this.page - 1);
    else if (this.current.section > 0) void this.show(this.current.section - 1, 'end');
  }

  setHighlights(all: Highlight[]) {
    this.highlights = all;
    this.paint();
  }

  setStyle(style: Shown) {
    this.style = style;
    if (!this.current) return;
    this.current.doc.getElementById('cho-style')!.textContent = this.css();
    this.relayout();
  }

  selectAtPointer() {
    return this.current?.pointer.selectAtPointer() ?? false;
  }

  clearSelection() {
    this.current?.doc.getSelection()?.removeAllRanges();
    this.current?.pointer.report();
  }

  boxOf(at: Spot) {
    const c = this.current;
    return c?.section === at.section ? boxOf(c.map.range(at), this.host.getBoundingClientRect()) : null;
  }

  pointerAt() {
    return this.current?.pointer.place() ?? null;
  }

  textAt(y: number): Spot | null {
    const c = this.current;
    if (!c) return null;
    const [from, to] = [this.startOf(this.page), this.startOf(this.page + 1)];
    if (!c.map.text({ start: from, end: to }).trim()) return null;
    const at = y - this.host.getBoundingClientRect().top;
    // Offsets run down the page, so the first line that reaches this height can be found by bisection.
    let [lo, hi] = [from, to - 1];
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      const box = c.map.rect(mid);
      if (box && box.left < this.before + this.pitch - GAP && box.bottom < at) lo = mid + 1;
      else hi = mid;
    }
    // Below the last line there is only the space after it.
    const start = Math.max(from, Math.min(lo, to - 20));
    return { section: c.section, start, end: Math.min(c.map.length, start + 60) };
  }

  get room() {
    return this.host.clientHeight - BOTTOM;
  }

  passage(at: Spot): Passage | null {
    const c = this.current;
    const range = c?.section === at.section ? c.map.range(at) : null;
    if (!c || !range) return null;
    const { left } = c.flow.parentElement!.getBoundingClientRect();
    const right = left + this.pitch - GAP;
    // The other pages stand beside this one, out of sight.
    const here = letterBoxes(range).filter((r) => r.left < right && r.right > left);
    if (!here.length) return null;
    const lines = toLines(here);
    // All lines may be full, except the last one: it can be the end of a paragraph.
    const next = c.map.rect(at.end);
    lines.forEach((line, i) => {
      if (i < lines.length - 1 || (next && next.left > line.left && next.left < right && next.top < line.bottom && next.bottom > line.top)) line.edge = right;
    });
    // Only the first line can have other words before it.
    const prior = c.map.range({ start: Math.max(0, at.start - 40), end: at.start });
    if (prior && letterBoxes(prior).some((r) => r.left < lines[0].left && r.right > left && r.top < lines[0].middle && r.bottom > lines[0].middle)) lines[0].start = left;
    const first = c.map.rect(at.start);
    return { lines, begins: !!first && first.left >= left - 2 && first.left < right };
  }

  mark(at: Spot | null) {
    this.marked = at;
    this.paint();
  }

  destroy() {
    this.load++;
    this.resizer.disconnect();
    this.host.replaceChildren();
    this.current = null;
  }

  // ---- Loading a section --------------------------------------------------------------

  private fetch(section: number): Promise<Section> {
    let entry = this.cache.get(section);
    if (!entry) {
      entry = api.section(this.book.book.id, section);
      entry.catch(() => this.cache.delete(section));
      this.cache.set(section, entry);
      if (this.cache.size > 6) this.cache.delete(this.cache.keys().next().value!);
    }
    return entry;
  }

  /** Returns false if a newer request took over. */
  private async show(section: number, target: Target): Promise<boolean> {
    const ticket = ++this.load;
    if (this.current?.section === section) {
      this.settle(target);
      return true;
    }
    const content = await this.fetch(section);
    if (ticket !== this.load) return false;

    const frame = document.createElement('iframe');
    // Same-origin lets the reader measure text. Scripts are stripped by the core and blocked by
    // the policy below; allow-scripts is only here because WebKit otherwise ignores our listeners.
    frame.setAttribute('sandbox', 'allow-same-origin allow-scripts');
    frame.title = 'Book text';
    frame.style.visibility = 'hidden';
    frame.srcdoc = this.page_(content);
    const loaded = new Promise((done) => frame.addEventListener('load', done, { once: true }));
    this.host.append(frame);
    await loaded;
    const doc = frame.contentDocument;
    if (ticket === this.load && doc) await Promise.race([doc.fonts.ready, wait(600)]);
    if (ticket !== this.load || !doc) {
      frame.remove();
      return false;
    }

    const flow = doc.getElementById('cho-flow')!;
    const map = new TextMap(flow);
    if (map.length !== content.len) {
      console.error(`Text offsets differ in section ${section}: ${map.length} here, ${content.len} in the core`);
    }
    const old = this.current;
    old?.pointer.destroy();
    leftAlign(flow);
    const layer = { map, section };
    const pointer = new Pointer({
      doc,
      events: this.events,
      highlights: () => this.highlights,
      root: doc.documentElement,
      layerAt: (node) => (node && flow.contains(node) ? layer : null),
      blockAt: (_, offset) => blockSpan(map, offset),
      origin: () => this.host.getBoundingClientRect(),
      marginAt: (x) => (x < this.before ? 'left' : x > this.before + this.pitch - GAP ? 'right' : null),
      blank: () => this.events.select(null),
    });
    this.current = { section, frame, doc, win: frame.contentWindow!, flow, map, pointer };
    this.listen(this.current);
    // A bold or italic face can arrive after the pages were measured.
    doc.fonts.addEventListener('loadingdone', () => this.current?.doc === doc && this.relayout());
    this.layout();
    this.paint();
    this.settle(target);
    frame.style.visibility = '';
    old?.frame.remove();
    // Someone who turns pages with a focused arrow keeps it.
    if (!document.querySelector('.turn:focus-visible')) frame.contentWindow!.focus();
    for (const near of [section + 1, section - 1]) {
      if (near >= 0 && near < this.book.sections.length) this.fetch(near).catch(() => {});
    }
    return true;
  }

  private page_(s: Section): string {
    const attr = (v: string) => v.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');
    const policy = "default-src 'none'; script-src 'none'; img-src 'self' book: data:; font-src 'self' book: data:; style-src 'self' 'unsafe-inline' book:";
    const lang = shortLang(s.lang ?? this.book.book.language ?? '');
    return `<!doctype html><html lang="${attr(lang)}" dir="${attr(s.dir ?? 'ltr')}"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="${policy}">
${s.stylesheets.map((url) => `<link rel="stylesheet" href="${attr(url)}">`).join('')}
${s.styles.map((css) => `<style>${css}</style>`).join('')}
<style>${BOOK_FONT_FACES}</style>
<style id="cho-style">${this.css()}</style></head>
<body class="${attr(s.bodyClass)}"><div id="cho-clip"><div id="cho-flow">${s.html}</div></div></body></html>`;
  }

  private css(): string {
    const { font, line } = SIZES[this.style.size];
    return `${themeCss(this.style.theme)}
html { font-size: ${font}px !important; overflow: hidden !important; height: 100% !important; margin: 0 !important; padding: 0 !important; background: var(--page) !important; -webkit-text-size-adjust: none; }
body { margin: 0 !important; padding: 0 !important; border: 0 !important; width: auto !important; max-width: none !important; height: 100% !important; font-size: 1rem !important; background: var(--page) !important; color: var(--ink) !important; font-family: ${BOOK_FONT} !important; cursor: default; }
#cho-clip { position: absolute; clip-path: inset(-6px -12px); }
#cho-flow { height: 100%; column-count: 1; column-fill: auto; column-gap: ${GAP}px; line-height: ${line / font}; overflow-wrap: break-word; hyphens: manual !important; -webkit-hyphens: manual !important; text-wrap: pretty; }
#cho-flow :is(p, li, blockquote, dd, dt, div) { line-height: ${line / font} !important; orphans: 2; widows: 2; hyphens: manual !important; -webkit-hyphens: manual !important; }
#cho-flow :not(pre, code, kbd, samp, pre *, code *, svg *, math, math *) { font-family: inherit !important; }
#cho-flow :is(h1, h2, h3, h4, h5, h6) { break-after: avoid; line-height: 1.25; }
#cho-flow :is(img, svg) { max-width: 100% !important; max-height: calc(var(--page-height) - 3rem) !important; object-fit: contain; break-inside: avoid; vertical-align: middle; }
${this.style.theme === 'dark' ? '#cho-flow img.ink { filter: invert(.86) hue-rotate(180deg); }' : ''}
#cho-flow :is(pre, table) { max-width: 100%; }
#cho-flow pre { white-space: pre-wrap !important; overflow-wrap: anywhere; tab-size: 4; font-size: .85em; }
#cho-flow :not(a, a *, svg *, img, math *) { color: inherit !important; background-color: transparent !important; }
#cho-flow a:not([href]), #cho-flow a:not([href]) * { color: inherit !important; }
#cho-flow a[href] { color: var(--blue) !important; cursor: pointer; }
::selection { background: var(--tint); }
::highlight(cho-mark) { background-color: var(--mark); color: var(--mark-ink); }
::highlight(cho-ask) { background-color: var(--tint); }
::highlight(cho-flash) { background-color: var(--blue); color: var(--on-blue); }`;
  }

  // ---- Pages --------------------------------------------------------------------------

  private layout() {
    const c = this.current!;
    const width = this.host.clientWidth;
    const height = this.host.clientHeight;
    if (!width || !height) return;
    const { left, column, margin } = placeColumn(width, SIZES[this.style.size].column);
    this.margin = margin ? left + column : null;
    this.before = left;
    this.pitch = column + GAP;
    const page = height - TOP - BOTTOM;
    c.flow.parentElement!.style.cssText = `left:${left}px;top:${TOP}px;width:${column}px;height:${page}px;--page-height:${page}px`;
    c.flow.style.width = c.flow.style.columnWidth = `${column}px`;
    this.pages = Math.max(1, Math.round((c.flow.scrollWidth + GAP) / this.pitch));
  }

  private relayout() {
    if (!this.current) return;
    this.layout();
    this.place(this.pageOf(this.anchor), false);
    this.current.pointer.refresh();
  }

  private settle(target: Target) {
    this.turn(target === 'end' ? this.pages - 1 : this.pageOf(target.offset), target === 'end' ? undefined : target.offset);
  }

  private pageOf(offset: number): number {
    const { map, flow } = this.current!;
    const box = offset > 0 ? map.rect(offset) : null;
    if (!box) return offset > 0 ? this.pages - 1 : 0;
    const column = Math.floor((box.left - flow.getBoundingClientRect().left + GAP / 2) / this.pitch);
    return Math.min(this.pages - 1, Math.max(0, column));
  }

  /** First offset on a page, found by bisection because offsets run in page order. */
  private startOf(page: number): number {
    if (page <= 0) return 0;
    const { map } = this.current!;
    if (page >= this.pages) return map.length;
    let lo = 0;
    let hi = map.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (this.pageOf(mid) < page) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  }

  private turn(page: number, offset?: number) {
    this.clearSelection();
    this.anchor = offset ?? this.startOf(page);
    this.place(page, true);
  }

  private place(page: number, moved: boolean) {
    const c = this.current!;
    this.page = page;
    c.flow.style.transform = `translateX(${-page * this.pitch}px)`;
    const { left } = this.host.getBoundingClientRect();
    const margin = this.margin === null ? null : left + this.margin;
    this.events.place(
      {
        section: c.section, start: this.startOf(page), end: this.startOf(page + 1), page: page + 1, pages: this.pages, margin, before: left + this.before, gutter: true,
        first: c.section === 0 && page === 0,
        last: c.section === this.book.sections.length - 1 && page === this.pages - 1,
      },
      moved,
    );
  }

  // ---- Input --------------------------------------------------------------------------

  private paint() {
    if (this.current) paint(this.current.win, [this.current], this.highlights, this.marked);
  }

  private listen({ doc, win }: Loaded) {
    // Dragging a selection past the edge must not scroll the page out of place.
    win.addEventListener('scroll', () => win.scrollTo(0, 0));
    doc.addEventListener('keydown', (e) => this.events.key(e));
    doc.addEventListener('wheel', (e) => this.wheel(e), { passive: true });
  }

  /** One swipe or wheel notch turns one page, however long its momentum lasts. */
  wheel(e: WheelEvent) {
    const now = performance.now();
    if (now - this.swipe.last > 160) this.swipe = { sum: 0, last: now, locked: false };
    this.swipe.last = now;
    if (this.swipe.locked) return;
    this.swipe.sum += Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
    if (Math.abs(this.swipe.sum) < 40) return;
    this.swipe.locked = true;
    if (this.swipe.sum > 0) this.next();
    else this.prev();
  }
}

/** Justified text shows wide gaps in a column this narrow. Centred text stays centred. */
function leftAlign(flow: HTMLElement) {
  const win = flow.ownerDocument.defaultView!;
  for (const el of flow.querySelectorAll<HTMLElement>('p, li, blockquote, dd, div, section')) {
    if (win.getComputedStyle(el).textAlign === 'justify') el.style.setProperty('text-align', 'start', 'important');
  }
}

const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** EPUBs often use three-letter codes, which browsers do not hyphenate. */
function shortLang(code: string): string {
  try {
    return Intl.getCanonicalLocales(code.trim())[0] ?? '';
  } catch {
    return '';
  }
}
