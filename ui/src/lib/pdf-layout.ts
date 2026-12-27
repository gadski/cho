// Turns the printed pages of a PDF into the blocks of a book: headings, paragraphs that run on
// over lines and pages, notes, tables and pictures. A block never holds text, only where its text
// is on the pages, so whatever goes wrong here can misplace the author's words but not change them.
import type { TextContent, PageLink, Target } from './pdf-text';

/** A stretch of a page's text: page, start, end. */
export type Run = [number, number, number];
/** b bold, i italic, s superscript, m marked with colour in the file, a link. */
export type Mark = [number, number, number, 'b' | 'i' | 's' | 'm' | 'a', string?];
export interface Block {
  kind: 'p' | 'heading' | 'note' | 'item' | 'quote' | 'caption' | 'code' | 'table' | 'figure';
  runs: Run[];
  marks: Mark[];
  level?: number;
  center?: boolean;
  /** Spaces in front of each run of a code block. */
  indents?: number[];
  cells?: Run[][][];
  image?: string;
  width?: number;
  alt?: string;
  /** Drawn in lines and letters, so it can take the colours of the page. */
  ink?: boolean;
}
export interface Doubt { page: number; why: 'table' | 'columns' | 'drawing' | 'formula' | 'order' }
export interface Layout { blocks: Block[]; doubts: Doubt[] }
/** Left, bottom, right, top, in points from the bottom left of the page. */
export type Rect = [number, number, number, number];
export interface Figure { page: number; name: string; rect: Rect; ink: boolean }

export interface PageInput {
  content: TextContent;
  view: Rect;
  fonts: Record<string, string>;
  pictures: Rect[];
  /** Everything drawn that is not a picture or text. */
  drawings: Rect[];
  /** Coloured boxes behind text. */
  colours: Rect[];
  links: (PageLink & { to: Target | null })[];
}
export interface TocEntry { depth: number; title: string; section: number; offset: number }

interface Bit { start: number; end: number; text: string; x: number; right: number; y: number; size: number; font: string }
interface Line {
  page: number; bits: Bit[]; start: number; end: number; text: string;
  x: number; right: number; y: number; size: number; bold: boolean; mono: boolean; maths: number;
  /** Edges of the text column the line is in. */
  left: number; edge: number; column: number;
}

const BOLD = /bold|cmb|bx\d|black|heavy|semib|demi|[-,]bd/i;
const ITALIC = /italic|oblique|[-,]it\b|slanted|cmti|cmsl/i;
const MONO = /mono|courier|consol|menlo|code|typewriter|cmtt|sftt|lettergothic/i;
const MATHS = /cmmi|cmsy|cmex|msam|msbm|math|symbol|euler|mtmi|mtsy/i;
const CAPTION = /^\s*(рис|табл|figure|fig|table|схема|chart|диаграмма|listing)[а-яa-z]*\.?\s*[\d№IVX]/i;
const BULLET = /^\s*([•◦▪●■‣·*–—-]|\(?\d{1,2}[.)]|[a-zа-я][)])\s+\S/;

const median = (v: number[]) => [...v].sort((a, b) => a - b)[v.length >> 1] ?? 0;
function mode(values: Iterable<[number, number]>): number {
  const counts = new Map<number, number>();
  for (const [v, n] of values) counts.set(v, (counts.get(v) ?? 0) + n);
  return [...counts].reduce((best, c) => (c[1] > best[1] ? c : best), [0, 0])[0];
}
const inside = ([a, b, c, d]: Rect, x: number, y: number) => x >= a && x <= c && y >= b && y <= d;

/** The lines of a page in the order the file has them. Offsets count as `pageText` does. */
function readLines(page: number, { content, fonts }: PageInput): Line[] {
  const out: Line[] = [];
  let line: Bit[] = [];
  let offset = 0;
  const flush = () => {
    if (!line.length) return;
    const chars = line.reduce((n, b) => n + b.text.length, 0);
    const share = (test: RegExp) => line.reduce((n, b) => n + (test.test(b.font) ? b.text.length : 0), 0) / chars;
    const size = mode(line.map((b) => [b.size, b.text.length]));
    out.push({
      page, bits: line, start: line[0].start, end: line.at(-1)!.end, text: line.map((b) => b.text).join(' '),
      x: Math.min(...line.map((b) => b.x)), right: Math.max(...line.map((b) => b.right)),
      y: line.find((b) => b.size === size)!.y, size,
      bold: share(BOLD) > 0.95, mono: share(MONO) > 0.8, maths: share(MATHS), left: 0, edge: 0, column: 0,
    });
    line = [];
  };
  for (const i of content.items) {
    if (!('str' in i)) continue;
    const [a, b, , , x, y] = i.transform as number[];
    const upright = Math.abs(b) <= Math.abs(a);
    if (i.str.trim() && upright) {
      const last = line.at(-1);
      const size = Math.round((i.height || Math.abs(a)) * 2) / 2;
      // A raised or lowered bit, such as a note number, stays in its line.
      const same = last && Math.abs(y - line[0].y) < Math.max(size, line[0].size) * 0.55 && x > last.right - last.size * 0.4;
      if (!same) flush();
      line.push({ start: offset, end: offset + i.str.length, text: i.str, x, right: x + i.width, y, size, font: fonts[i.fontName] ?? '' });
    }
    offset += i.str.length + (i.hasEOL ? 1 : 0);
  }
  flush();
  return out;
}

/** Where the gap between two columns of text is, or null if there is one column. */
function findGutter(lines: Line[], body: number): number | null {
  const x0 = Math.min(...lines.map((l) => l.x));
  const width = Math.max(...lines.map((l) => l.right)) - x0;
  let best: { at: number; crossed: number } | null = null;
  for (let at = x0 + width * 0.35; at < x0 + width * 0.65; at += 2) {
    const [a, b] = [lines.filter((l) => l.right <= at + 1), lines.filter((l) => l.x >= at - 1)];
    const crossed = lines.length - a.length - b.length;
    const full = (side: Line[]) => side.filter((l) => l.right - l.x > width * 0.35 && l.size > body * 0.7).length;
    if (full(a) >= 6 && full(b) >= 6 && crossed < lines.length * 0.2 && (!best || crossed < best.crossed)) best = { at, crossed };
  }
  return best?.at ?? null;
}

/** Sorts lines into columns and tells each one the edges of its own. */
function setColumns(lines: Line[], body: number, gutter: number | null) {
  for (const l of lines) l.column = gutter === null || (l.x < gutter - 3 && l.right > gutter + 3) ? 0 : l.x >= gutter - 3 ? 2 : 1;
  for (const column of [0, 1, 2]) {
    const all = lines.filter((l) => l.column === column);
    const text = all.filter((l) => Math.abs(l.size - body) < 1);
    const from = text.length > 2 ? text : all;
    if (!from.length) continue;
    const usual = mode(from.map((l) => [Math.round(l.x), 1]));
    // Where most lines begin is the margin, unless many begin a little to the left of it.
    const lefts = from.map((l) => Math.round(l.x)).filter((x) => x < usual - 2);
    const left = lefts.length > from.length * 0.2 ? mode(lefts.map((x) => [x, 1])) : usual;
    const rights = from.map((l) => l.right).sort((p, q) => p - q);
    const edge = rights[Math.floor(rights.length * 0.9)];
    for (const l of all) [l.left, l.edge] = [left, edge];
  }
}

/** Page numbers and running titles: what stands at the same height on page after page. */
function furniture(pages: Line[][]): Set<Line> {
  const out = new Set<Line>();
  const plain = (l: Line) => l.text.replace(/\d+/g, '#').replace(/\s+/g, ' ').trim().toLowerCase();
  const number = (l: Line) => Number(l.text.match(/^\s*[-–—]?\s*(\d{1,4})\b/)?.[1] ?? l.text.match(/\b(\d{1,4})\s*[-–—]?\s*$/)?.[1] ?? NaN);
  for (const edge of ['top', 'bottom'] as const) {
    for (const depth of [0, 1]) {
      const found = pages.flatMap((lines) => {
        const rest = lines.filter((l) => !out.has(l)).sort((a, b) => (edge === 'top' ? b.y - a.y : a.y - b.y));
        // Below the first line, only one that stands on the same height as a title counts.
        return rest[0] && (!depth || lines.some((l) => out.has(l))) ? [rest[0]] : [];
      });
      const near = (l: Line, m: Line) => Math.abs(l.y - m.y) < 5;
      const texts = new Map<string, Line[]>();
      for (const l of found) texts.set(plain(l), [...(texts.get(plain(l)) ?? []), l]);
      const shifts = new Map<number, number>();
      for (const l of found) {
        const shift = number(l) - l.page;
        if (!Number.isNaN(shift)) shifts.set(shift, (shifts.get(shift) ?? 0) + 1);
      }
      // Set apart from the text at the same height on many pages, and not in the style of a heading.
      const apart = (l: Line) => {
        const next = pages[l.page].filter((m) => (edge === 'top' ? m.y < l.y - 1 : m.y > l.y + 1)).map((m) => Math.abs(m.y - l.y));
        return next.length > 0 && Math.min(...next) > l.size * 1.7;
      };
      const body = median(pages.flat().map((l) => l.size));
      const level = (l: Line) => found.filter((m) => near(l, m) && apart(m)).length >= Math.max(3, pages.length * 0.4);
      for (const l of found) {
        const counted = (shifts.get(number(l) - l.page) ?? 0) >= Math.min(4, Math.max(2, pages.length * 0.5));
        const repeated = l.text.length < 120 && texts.get(plain(l))!.filter((m) => near(l, m)).length >= 3;
        if ((counted && l.text.length < 120) || (l.size <= body && !l.bold && l.text.length < 120 && apart(l) && level(l)) || (repeated && /\p{L}|#/u.test(plain(l)))) out.add(l);
      }
    }
  }
  return out;
}

/** Marks such as "(42:)" that tell where a page of the printed original began. */
function originalPages(pages: string[]): Run[] {
  const found: { run: Run; n: number }[] = [];
  pages.forEach((text, page) => {
    for (const m of text.matchAll(/\((\d{1,4}):\)/g)) found.push({ run: [page, m.index, m.index + m[0].length], n: Number(m[1]) });
  });
  const rising = found.filter((f, i) => !i || f.n > found[i - 1].n).length;
  return found.length >= 10 && rising > found.length * 0.9 ? found.map((f) => f.run) : [];
}

interface Row { y: number; cells: Line[] }
/** Splits a line where the gap is too wide for a space. */
function cellsOf(line: Line, gap = 1.6): Line[] {
  const out: Line[] = [];
  for (const bit of line.bits) {
    const last = out.at(-1);
    if (last && bit.x - last.right < line.size * gap) {
      last.bits.push(bit);
      Object.assign(last, { right: bit.right, end: bit.end, text: `${last.text} ${bit.text}` });
    } else out.push({ ...line, bits: [bit], start: bit.start, end: bit.end, text: bit.text, x: bit.x, right: bit.right });
  }
  return out;
}

/** A title and its page number, as in contents. */
function isRow(l: Line): boolean {
  const cells = cellsOf(l);
  return /(?:[.…]\s*){4}\d+\s*$/.test(l.text) || (cells.length === 2 && /^[\s.…\d]+$/.test(cells[1].text) && l.right > l.edge - 8);
}

/** Groups of lines that stand side by side in at least two rows. */
function findTables(lines: Line[]): { lines: Set<Line>; rows: Line[][][] }[] {
  const rows: (Row & { from: Line[] })[] = [];
  for (const l of [...lines].sort((a, b) => b.y - a.y)) {
    const row = rows.at(-1);
    if (row && row.y - l.y < l.size * 0.5) {
      row.cells.push(...cellsOf(l));
      row.from.push(l);
    } else rows.push({ y: l.y, cells: cellsOf(l), from: [l] });
  }
  const out: { lines: Set<Line>; rows: Line[][][] }[] = [];
  for (let i = 0; i < rows.length; i++) {
    if (rows[i].cells.length < 2) continue;
    let end = i;
    for (let j = i + 1; j < rows.length; j++) {
      const r = rows[j];
      const step = rows[j - 1].y - r.y;
      if (step > r.cells[0].size * 3) break;
      if (r.cells.length > 1) end = j;
      else if (j - end > 3 || r.cells[0].right - r.cells[0].x > (r.cells[0].edge - r.cells[0].left) * 0.75) break;
    }
    // The last row may have more lines in one cell.
    while (rows[end + 1] && end > i && rows[end + 1].cells.length === 1) {
      const r = rows[end + 1].cells[0];
      const above = rows[end].cells.find((c) => Math.abs(c.x - r.x) < 3);
      if (!above || rows[end].y - r.y > r.size * 1.4 || r.right - r.x > (r.edge - r.left) * 0.6) break;
      end++;
    }
    // Cells of a table can stand closer together than parts of an ordinary line.
    const part = rows.slice(i, end + 1).map((r) => ({ ...r, cells: r.from.flatMap((l) => cellsOf(l, 0.6)).sort((a, b) => a.x - b.x) }));
    const multi = part.filter((r) => r.cells.length > 1);
    // Contents and indexes have a title and a page number on each line.
    const contents = multi.filter((r) => r.cells.length === 2 && /^[\s.…\d]+$/.test(r.cells[1].text) && r.cells[1].right > r.cells[1].edge - 8);
    if (multi.length >= 2 && contents.length < multi.length * 0.7) {
      // Columns are the stretches that no row leaves empty in between.
      const spans: [number, number][] = [];
      const widest = Math.max(...part.map((r) => r.cells.length));
      for (const c of part.filter((r) => r.cells.length === widest).flatMap((r) => r.cells).sort((a, b) => a.x - b.x)) {
        const last = spans.at(-1);
        if (last && c.x < last[1] - 1) last[1] = Math.max(last[1], c.right);
        else spans.push([c.x, c.right]);
      }
      const table: Line[][][] = [];
      for (const r of part) {
        const fresh = r.cells.length > 1 || !table.length || r.cells[0].x > spans[0][1];
        if (fresh) table.push(spans.map(() => []));
        for (const c of r.cells) {
          const at = spans.reduce((best, s, k) => (Math.abs(s[0] + s[1] - c.x - c.right) < Math.abs(spans[best][0] + spans[best][1] - c.x - c.right) ? k : best), 0);
          table.at(-1)![at].push(c);
        }
      }
      out.push({ lines: new Set(part.flatMap((r) => r.from)), rows: table });
    }
    i = end;
  }
  return out;
}

/** Drawings that belong together, as one box each. */
function clusters(rects: Rect[], gap: number): { rect: Rect; count: number }[] {
  const out: { rect: Rect; count: number }[] = [];
  for (const r of rects) {
    let joined = { rect: [...r] as Rect, count: 1 };
    for (let i = 0; i < out.length; i++) {
      const [a, b, c, d] = out[i].rect;
      const [x, y, z, w] = joined.rect;
      if (a - gap > z || x - gap > c || b - gap > w || y - gap > d) continue;
      joined = { rect: [Math.min(a, x), Math.min(b, y), Math.max(c, z), Math.max(d, w)], count: joined.count + out[i].count };
      out.splice(i, 1);
      i = -1;
    }
    out.push(joined);
  }
  return out;
}

const norm = (s: string) => s.toLowerCase().replace(/^\s*[\d.]+\s+(?=\p{L})/u, '').replace(/[^\p{L}\p{N}]/gu, '');
const ENDED = /[.!?…:;][)\]»”"’'\d*]*\s*$/;

/** Whether `line` goes on with the paragraph that ends in `last`. */
function goesOn(first: Line, last: Line, line: Line, count: number, pitch: number, indents: boolean): boolean {
  if (Math.abs(line.size - last.size) > last.size * 0.12 || line.mono !== last.mono) return false;
  if (line.bold !== last.bold && (last.bold ? first.bold && count <= 3 : line.right - line.x < (line.edge - line.left) * 0.9)) return false;
  // A page number in the contents that did not fit on the line of its title.
  const number = (l: Line) => /^[\s.…]*\d+\s*$/.test(l.text) && l.x > (l.left + l.edge) / 2 && l.right > l.edge - 8;
  if (isRow(last) || number(last)) return false;
  if (line.page === last.page && line.column === last.column && line.x >= last.right - 2 && Math.abs(last.y - line.y) < last.size * 0.5) return true;
  if (number(line) && line.page === last.page && last.y - line.y < line.size * 1.9) return true;
  if (line.mono && line.page === last.page && line.column === last.column) return last.y - line.y < line.size * 1.9;
  const text = line.text.trimStart();
  const small = /^[\p{Ll},;)»”]/u.test(text);
  const cut = /[-\u2010\u00AD]\s*$/.test(last.text);
  const em = line.size;
  const inset = line.x - line.left;
  const word = text.match(/^\S+/)![0].length * (line.right - line.x) / Math.max(1, line.text.length);
  const short = last.right + em * 0.3 + word < last.edge - em * 0.2;
  const centred = (l: Line) => l.x - l.left > em * 1.5 && Math.abs(l.x - l.left - (l.edge - l.right)) < em * 1.5;
  if (line.page !== last.page || line.column !== last.column) {
    if (line.bold && last.bold) return false;
    if (small || cut) return true;
    return !short && !BULLET.test(text) && inset < em * 0.8 && (indents || !ENDED.test(last.text));
  }
  if (last.y - line.y > pitch * line.size * 1.35) return false;
  if (centred(line) && centred(last)) return true;
  if (cut && /^\p{Ll}/u.test(text)) return true;
  if (BULLET.test(text) && !small && (short || inset > em * 0.5)) return false;
  // Lines of a list or a reference can hang under the first one.
  if (count > 1 && Math.abs(line.x - last.x) < 2) return !short || small;
  if (line.x > last.x + em * 0.6) return count === 1 ? !short && (small || first.x <= first.left + 2 && !indents) : small && !short;
  if (count > 1 && line.x < last.x - em * 0.6) return false;
  return !short || (small && !ENDED.test(last.text));
}

/** Groups the parts of printed lines that have a formula in them. */
function formulaRows(lines: Line[], body: number): Line[][] {
  const rows: Line[][] = [];
  for (const l of lines) {
    const row = rows.at(-1);
    const last = row?.at(-1);
    // Large signs such as a sum hang from another height, and accents stand over their letter.
    const sign = (x: Line) => x.text.trim().length < 2 || (x.maths > 0.5 && x.text.trim().length < 4);
    const level = last && Math.abs(l.y - (row!.findLast((x) => !sign(x)) ?? last).y);
    if (last && l.column === last.column && l.x > last.x - body * 0.6 && l.x < last.right + body * 2 && level! < body * (sign(l) || sign(last) ? 1.6 : 0.6)) row!.push(l);
    else rows.push([l]);
  }
  return rows.filter((r) => r.some((l) => l.maths > 0.3) && (r.length > 1 || r[0].x > r[0].left + body));
}

export function readLayout(input: PageInput[], texts: string[], toc: TocEntry[]): Layout & { figures: Figure[] } {
  const pages = input.map((p, i) => readLines(i, p));
  const body = mode(pages.flat().map((l) => [l.size, l.text.length])) || 12;
  const doubts: Doubt[] = [];
  const doubt = (page: number, why: Doubt['why']) => {
    if (!doubts.some((d) => d.page === page && d.why === why)) doubts.push({ page, why });
  };
  const figures: Figure[] = [];
  /** Lines with formulas in them come in parts: those within a sentence, and those that stand alone. */
  const sentences = new Map<Line, Line[]>();
  const displayed = new Map<Line, Line[]>();
  const skip = furniture(pages);
  const originals = originalPages(texts);
  const flow: ({ line: Line; note?: boolean } | { block: Block; page: number })[] = [];
  const steps: [number, number][] = [];

  // When most pages have two columns, all have, even those with too little text to tell.
  const gutters = pages.map((lines) => (lines.length ? findGutter(lines.filter((l) => !skip.has(l)), body) : null));
  const twos = gutters.filter((g) => g !== null);
  const usual = twos.length > pages.length * 0.5 ? median(twos) : null;

  pages.forEach((all, page) => {
    const { view, pictures, drawings } = input[page];
    const area = (r: Rect) => Math.max(0, r[2] - r[0]) * Math.max(0, r[3] - r[1]);
    let lines = all.filter((l) => !skip.has(l) && !(originals.length && /^\s*\d{1,4}\s*$/.test(l.text) && l.right - l.x < 40 && l.x < l.edge / 2));
    const gutter = usual ?? gutters[page];
    const two = gutter !== null;
    setColumns(lines, body, gutter);
    if (two) {
      const order = lines.map((l) => l.column).filter((c) => c);
      if (order.filter((c, i) => i && c !== order[i - 1]).length > 3) {
        // The file goes from side to side, so read down one column and then the other.
        doubt(page, 'columns');
        const whole = lines.filter((l) => !l.column).map((l) => l.y);
        const band = (l: Line) => whole.filter((y) => y > l.y + 1).length;
        lines = [...lines].sort((a, b) => band(a) - band(b) || a.column - b.column || b.y - a.y);
      }
    }
    for (let i = 1; i < lines.length; i++) {
      const step = (lines[i - 1].y - lines[i].y) / lines[i].size;
      if (step > 0.8 && step < 2.5 && lines[i].size === body) steps.push([Math.round(step * 20) / 20, 1]);
    }

    // Pictures and drawings, with the words printed inside them.
    const boxes: Rect[] = pictures.filter((r) => area(r) > area(view) * 0.012 && area(r) < area(view) * 0.85);
    for (const { rect, count } of clusters(drawings, 10)) {
      const [w, h] = [rect[2] - rect[0], rect[3] - rect[1]];
      if (count < 6 || w < 70 || h < 50 || area(rect) > area(view) * 0.75) continue;
      const words = lines.filter((l) => inside(rect, (l.x + l.right) / 2, l.y));
      const prose = words.filter((l) => l.right - l.x > (l.edge - l.left) * 0.8).length;
      if (prose > 2 || findTables(words).length) continue;
      boxes.push(rect);
      doubt(page, 'drawing');
    }
    // Formulas that stand on their own are kept as they are printed.
    let sums: Line[] = [];
    const flushSums = () => {
      if (sums.length) {
        boxes.push([
          Math.min(...sums.map((l) => l.x)) - 4, Math.min(...sums.flatMap((l) => l.bits.map((b) => b.y))) - body * 0.6,
          Math.max(...sums.map((l) => l.right)) + 4, Math.max(...sums.flatMap((l) => l.bits.map((b) => b.y + b.size))) + 3,
        ]);
        doubt(page, 'formula');
      }
      sums = [];
    };
    for (const row of formulaRows(lines, body)) {
      const words = row[0].maths <= 0.3 && (row[0].text.match(/\p{L}/gu)?.length ?? 0) > 4 && row[0].x < row[0].left + body * 2.5;
      for (const l of row) (words ? sentences : displayed).set(l, row);
    }
    for (const l of lines) {
      if (sentences.has(l)) { flushSums(); continue; }
      if (displayed.has(l)) { sums.push(l); continue; }
      const near = sums.length && Math.abs(sums.at(-1)!.y - l.y) < body * 2.2;
      if (l.maths > 0.3 && l.x > l.left + body || (near && l.maths > 0 && l.x > l.left + body * 2 && l.text.length < 30)) sums.push(l);
      else flushSums();
    }
    flushSums();
    const joined = clusters(boxes, 2).map((c) => c.rect);
    const photo = (r: Rect) => pictures.some((q) => q[0] < r[2] && q[2] > r[0] && q[1] < r[3] && q[3] > r[1] && area(q) > area(r) * 0.2);
    const placed = joined.map((rect, i) => {
      const words = lines.filter((l) => inside(rect, (l.x + l.right) / 2, l.y + l.size * 0.3));
      lines = lines.filter((l) => !words.includes(l));
      const name = `${page + 1}-${i + 1}.png`;
      const ink = !photo(rect);
      figures.push({ page, name, rect, ink });
      const block: Block = {
        kind: 'figure', runs: [], marks: [], image: name, width: Math.round((rect[2] - rect[0]) * 1.55),
        ink, alt: words.map((l) => l.text).join(' ').replace(/\s+/g, ' ').trim(),
      };
      return { rect, block };
    });

    const tables = [0, 1, 2].flatMap((c) => findTables(lines.filter((l) => l.column === c && !sentences.has(l))));
    if (tables.length) doubt(page, 'table');

    // Small print at the foot of the page, under text of the usual size.
    const down = [...lines].sort((a, b) => a.y - b.y);
    const notes = new Set<Line>();
    for (const l of down) {
      if (l.size > body * 0.93) break;
      notes.add(l);
    }
    if (notes.size === lines.length || ![...notes].some((l) => /^\s*[\d*†‡]/.test(l.text))) notes.clear();

    const rest = [...placed];
    let previous: Line | null = null;
    const before = (l: Line | null) => {
      for (const f of [...rest]) {
        const middle = (f.rect[1] + f.rect[3]) / 2;
        const same = !l || !l.column || (l.column === 1 ? f.rect[0] < l.edge : f.rect[2] > l.left);
        if (!l || (same && l.y < middle)) {
          flow.push({ block: f.block, page });
          rest.splice(rest.indexOf(f), 1);
        }
      }
    };
    const done = new Set<Line>();
    for (const line of lines) {
      if (done.has(line)) continue;
      before(line);
      const table = tables.find((t) => t.lines.has(line));
      if (table) {
        table.lines.forEach((l) => done.add(l));
        const cells = table.rows.map((row) => row.map((cell) => cell.map((l): Run => [page, l.start, l.end])));
        flow.push({ block: { kind: 'table', runs: [], cells, marks: table.rows.flat(2).flatMap((l) => marksOf(l, false)) }, page });
        continue;
      }
      if (previous && previous.column === line.column && line.y > previous.y + body * 2) doubt(page, 'order');
      flow.push({ line, note: notes.has(line) });
      previous = line;
    }
    before(null);
  });

  const pitch = mode(steps) || 1.2;
  const starts = pages.flat().filter((l) => !skip.has(l) && l.size === body);
  const indents = starts.filter((l) => l.x > l.left + body * 0.8 && l.x < l.left + body * 4).length > starts.length * 0.04;

  // Lines to paragraphs. Notes wait until the paragraph above them is complete.
  const blocks: { block?: Block; lines: Line[]; note: boolean }[] = [];
  let open: { lines: Line[]; note: boolean } | null = null;
  let waiting: { lines: Line[]; note: boolean }[] = [];
  let held: { block?: Block; lines: Line[]; note: boolean }[] = [];
  const release = () => {
    blocks.push(...waiting, ...held);
    [held, waiting] = [[], []];
  };
  for (const item of flow) {
    if ('block' in item) {
      // A picture or table in the middle of a sentence goes after its paragraph.
      held.push({ block: item.block, lines: [], note: false });
      const last = open?.lines.at(-1);
      if (!last || ENDED.test(last.text) || last.right < last.edge - last.size * 5) {
        open = null;
        release();
      }
      continue;
    }
    const { line, note } = item;
    if (note) {
      const last = waiting.at(-1);
      const same = last && last.lines[0].page === line.page && !/^\s*(\d{1,3}|[*†‡]+)[\s.)]?\s*\p{L}/u.test(line.text);
      if (same) last.lines.push(line);
      else waiting.push({ lines: [line], note: true });
      continue;
    }
    if (open && ((sentences.has(line) && sentences.get(line) === sentences.get(open.lines.at(-1)!)) || goesOn(open.lines[0], open.lines.at(-1)!, line, open.lines.length, pitch, indents))) {
      open.lines.push(line);
      continue;
    }
    // The words under a picture stay with it when it waits for the end of a paragraph.
    const under = held.at(-1);
    if (under?.lines.length ? goesOn(under.lines[0], under.lines.at(-1)!, line, under.lines.length, pitch, indents) : under && CAPTION.test(line.text)) {
      if (under!.lines.length) under!.lines.push(line);
      else held.push({ lines: [line], note: false });
      continue;
    }
    release();
    open = { lines: [line], note: false };
    blocks.push(open);
  }
  release();

  // Styles that headings use, with the depth the contents give them.
  const style = (l: Line) => `${l.size}${l.bold ? 'b' : ''}${l.x > l.left + l.size * 2 ? 'c' : ''}`;
  const byPlace = new Map<number, TocEntry[]>();
  for (const t of toc) byPlace.set(t.section, [...(byPlace.get(t.section) ?? []), t]);
  const titles = new Map<{ lines: Line[] }, number>();
  const depths = new Map<string, number[]>();
  for (const b of blocks) {
    if (b.block || b.note || b.lines.length > 5 || b.lines.some(isRow)) continue;
    const text = norm(b.lines.map((l) => l.text).join(' ').replace(/[-\u00AD]\s+/g, ''));
    const entry = text && byPlace.get(b.lines[0].page)?.find((t) => {
      const title = norm(t.title);
      return title.length > 1 && (text === title || (text.startsWith(title) && text.length < title.length + 6) || (title.startsWith(text) && text.length > title.length * 0.6));
    });
    if (!entry) continue;
    titles.set(b, entry.depth);
    depths.set(style(b.lines[0]), [...(depths.get(style(b.lines[0])) ?? []), entry.depth]);
  }
  const loud = (l: Line) => l.size > body * 1.12 || l.bold;
  const sizes = [...new Set(blocks.filter((b) => b.lines.length && b.lines.length < 5 && loud(b.lines[0])).map((b) => style(b.lines[0])))]
    .sort((a, b) => parseFloat(b) - parseFloat(a) || Number(b.endsWith('c')) - Number(a.endsWith('c')));

  const out: Block[] = [];
  for (const b of blocks) {
    if (b.block) {
      out.push(b.block);
      continue;
    }
    const { lines, note } = b;
    const first = lines[0];
    const text = lines.map((l) => l.text).join(' ');
    const em = first.size;
    const block: Block = { kind: 'p', runs: lines.map((l) => [l.page, l.start, l.end]), marks: [] };
    const wide = first.edge - first.left;
    const heading = titles.has(b) || (lines.length <= 4 && !isRow(first) && text.length < 220 && /\p{L}/u.test(text)
      && (first.size > body * 1.12 || (lines.every((l) => l.bold) && !/[.;,]\s*$/.test(text))));
    // A note put right into the text, below the paragraph it belongs to.
    if (note || /^\s*\*(?!\*)/.test(text)) block.kind = 'note';
    else if (first.mono) {
      block.kind = 'code';
      const char = median(lines.flatMap((l) => l.bits.map((x) => (x.right - x.x) / x.text.length))) || em * 0.6;
      const left = Math.min(...lines.map((l) => l.x));
      block.indents = lines.map((l) => Math.round((l.x - left) / char));
    } else if (heading) {
      block.kind = 'heading';
      const known = depths.get(style(first));
      block.level = Math.min(4, 1 + (titles.get(b) ?? (known ? median(known) : Math.max(0, sizes.indexOf(style(first))))));
    } else if (CAPTION.test(text) && lines.length < 8 && out.slice(-3).some((o) => o.image || o.cells)) block.kind = 'caption';
    else if (BULLET.test(text)) block.kind = 'item';
    else if (lines.length > 1 && !lines.some(isRow) && lines.every((l) => l.x > l.left + em * 1.2) && lines.slice(0, -1).every((l) => l.right < l.edge - em * 0.8)) block.kind = 'quote';
    if (block.kind === 'p' || block.kind === 'heading') {
      block.center = lines.every((l) => l.x > l.left + em * 1.5 && Math.abs(l.x - l.left - (l.edge - l.right)) < em * 1.2 && l.right - l.x < wide * 0.95) || undefined;
    }
    for (const l of lines) block.marks.push(...marksOf(l, block.kind === 'heading' || block.kind === 'code'));
    // The number at the end of a line in the contents says nothing once pages are gone.
    const row = block.kind === 'p' && lines.length <= 3 && block.marks.some((m) => m[3] === 'a' && m[4]?.startsWith('#'));
    const tail = row && text.match(/\S(\s*[\s.…]\s*\d+\s*)$/);
    if (row) {
      block.kind = 'item';
      block.center = undefined;
      const link = block.marks.find((m) => m[3] === 'a')![4];
      const entry = toc.find((t) => link === `#p${t.section}:${t.offset}`);
      block.level = tail ? entry?.depth ?? Math.max(0, Math.min(4, Math.round((first.x - first.left) / (em * 0.85)))) : 0;
    }
    if (tail) {
      const run = block.runs.at(-1)!;
      const cut = texts[run[0]].slice(run[1], run[2]).match(/[\s.…]*\d+\s*$/);
      if (cut) run[2] -= cut[0].length;
      if (run[2] <= run[1]) block.runs.pop();
    }
    block.runs = without(block.runs, originals);
    if (block.kind === 'code') block.runs = lines.map((l) => [l.page, l.start, l.end]);
    if (block.runs.some(([p, s, e]) => texts[p].slice(s, e).trim())) out.push(block);
  }
  for (const b of out) if (b.cells) b.cells = b.cells.map((row) => row.map((cell) => without(cell, originals)));
  return { blocks: out, doubts, figures };

  function marksOf(l: Line, plain: boolean): Mark[] {
    const marks: Mark[] = [];
    const add = (bit: Bit, kind: Mark[3], href?: string) => {
      const last = marks.findLast((m) => m[3] === kind && m[4] === href);
      if (last && l.bits.every((o) => o.start >= bit.start || o.end <= last[2])) last[2] = bit.end;
      else marks.push(href ? [l.page, bit.start, bit.end, kind, href] : [l.page, bit.start, bit.end, kind]);
    };
    const { colours, links } = input[l.page];
    for (const bit of l.bits) {
      if (!plain && BOLD.test(bit.font)) add(bit, 'b');
      if (!plain && ITALIC.test(bit.font)) add(bit, 'i');
      if (bit.size < l.size * 0.85 && bit.y > l.y + l.size * 0.15) add(bit, 's');
      // A box can cover part of a bit, so find the letters it covers by their share of the width.
      for (const [kind, rect, href] of [
        ...colours.map((r) => ['m', r, undefined] as const),
        ...links.map((k) => ['a', k.rect as Rect, k.to ? `#p${k.to.section}:${k.to.offset}` : k.url] as const),
      ]) {
        const middle = bit.y + bit.size * 0.3;
        if (!inside(rect, Math.min(Math.max(bit.x, rect[0]), bit.right), middle) || rect[2] < bit.x + 2) continue;
        const width = Math.max(1, bit.right - bit.x);
        const at = (x: number) => Math.round((Math.min(1, Math.max(0, (x - bit.x) / width))) * bit.text.length);
        const part = { ...bit, start: bit.start + at(rect[0]), end: bit.start + at(rect[2]) };
        if (part.end > part.start) add(part, kind, href);
      }
    }
    return marks;
  }
}

function without(runs: Run[], cuts: Run[]): Run[] {
  return runs.flatMap(([p, s, e]) => {
    const out: Run[] = [];
    for (const [q, a, b] of cuts) {
      if (q !== p || b <= s || a >= e) continue;
      if (a > s) out.push([p, s, a]);
      s = b;
    }
    if (s < e) out.push([p, s, e]);
    return out;
  });
}

/** Whether the text is good enough to read as a book. Scans and pages full of formulas are not. */
export function readable(input: PageInput[], texts: string[], layout: Layout): boolean {
  const words = texts.filter((t) => t.replace(/\s/g, '').length > 200).length;
  const scans = input.filter((p) => p.pictures.some(([a, b, c, d]) => (c - a) * (d - b) > (p.view[2] - p.view[0]) * (p.view[3] - p.view[1]) * 0.85)).length;
  const all = texts.join('');
  const broken = (all.match(/[\uE000-\uF8FF\uFFFD\u0000-\u0008]/g) ?? []).length;
  const hard = new Set(layout.doubts.filter((d) => d.why === 'formula' || d.why === 'order').map((d) => d.page)).size;
  return words > input.length * 0.5 && scans < input.length * 0.3 && broken < all.length * 0.01 && hard < input.length * 0.4;
}
