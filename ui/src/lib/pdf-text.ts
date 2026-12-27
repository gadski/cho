// What the text and links of a PDF page say about the book: paragraphs, contents and link targets.
// Nothing here touches the page itself, so it can be tested without drawing one.
import type { PDFDocumentProxy, PDFPageProxy } from 'pdfjs-dist';
import type { PdfIndex } from './api';

export type TextContent = Awaited<ReturnType<PDFPageProxy['getTextContent']>>;
interface Item { str: string; hasEOL: boolean; transform: number[]; width: number; height: number }
export interface Target { section: number; offset: number }
export interface PageLink { rect: number[]; dest?: unknown; url?: string }
type Toc = PdfIndex['toc'];

const items = (content: TextContent) => content.items.filter((i) => 'str' in i) as Item[];

/** Must match what `Page.render` leaves in the text layer. */
export function pageText(content: TextContent): string {
  return items(content).map((i) => i.str + (i.hasEOL ? '\n' : '')).join('');
}

/** Where on its page a target points, as a text offset: the first text at or below it. */
function targetOffset(content: TextContent, dest: unknown[]): number {
  const kind = (dest[1] as { name?: string } | undefined)?.name;
  const [x, y] = kind === 'XYZ' ? [dest[2], dest[3]] : kind === 'FitH' || kind === 'FitBH' ? [null, dest[2]] : [null, null];
  if (typeof y !== 'number') return 0;
  const left = typeof x === 'number' ? x - 5 : -Infinity;
  let offset = 0;
  for (const item of items(content)) {
    if (item.str.trim() && item.transform[5] <= y && item.transform[4] >= left) return offset;
    offset += item.str.length + (item.hasEOL ? 1 : 0);
  }
  return 0;
}

/** Follows a link or an outline entry. Null when it points nowhere. */
export async function resolveDest(
  pdf: PDFDocumentProxy, dest: unknown, content: (section: number) => Promise<TextContent>,
): Promise<Target | null> {
  try {
    const array = (typeof dest === 'string' ? await pdf.getDestination(dest) : dest) as unknown[] | null;
    if (!array) return null;
    const section = typeof array[0] === 'number' ? array[0] : await pdf.getPageIndex(array[0] as never);
    return { section, offset: targetOffset(await content(section), array) };
  } catch {
    return null;
  }
}

/** Links on a page that lead somewhere else in the book or to the web. */
export async function pageLinks(page: PDFPageProxy): Promise<PageLink[]> {
  const all = await page.getAnnotations();
  return all.filter((a) => a.subtype === 'Link' && (a.dest || a.url)).map((a) => ({ rect: a.rect, dest: a.dest, url: a.url }));
}

interface Line { start: number; text: string; x: number; right: number; y: number; size: number }

function lines(content: TextContent): Line[] {
  const out: Line[] = [];
  let line: Line | null = null;
  let offset = 0;
  for (const i of items(content)) {
    if (i.str.trim()) {
      const [x, y] = [i.transform[4], i.transform[5]];
      if (!line) out.push((line = { start: offset, text: '', x, right: x, y, size: i.height }));
      line.text += i.str;
      line.right = Math.max(line.right, x + i.width);
      line.size = Math.max(line.size, i.height);
    }
    offset += i.str.length + (i.hasEOL ? 1 : 0);
    if (i.hasEOL) line = null;
  }
  return out;
}

/** Offsets where a paragraph, a heading or a page number starts. PDFs only store lines. */
export function paragraphs(content: TextContent): number[] {
  const all = lines(content);
  const rights = all.map((l) => l.right).sort((a, b) => a - b);
  const number = (l: Line) => /^\s*[-–—]?\s*\d+\s*[-–—]?\s*$/.test(l.text);
  const edge = rights[Math.floor(rights.length * 0.8)] ?? 0;
  return all.filter((l, i) => {
    const before = all[i - 1];
    if (!before) return true;
    // The printed page number, above or below the text.
    if ((i === 1 && number(before)) || (i === all.length - 1 && number(l))) return true;
    const drop = before.y - l.y;
    const em = Math.min(l.size, before.size);
    if (Math.abs(l.size - before.size) > em * 0.15) return true;
    if (drop > em * 1.9) return true;
    // A sentence runs on over a line, and into the next column.
    if (drop < 0 || /^[\p{Ll}\d]/u.test(l.text.trim()) || /[-\u00AD]$/.test(before.text)) return false;
    return l.x > before.x + em * 0.8 || before.right < edge - em * 4;
  }).map((l) => l.start);
}

/** The text inside a link's box. */
function label(content: TextContent, [x1, y1, x2, y2]: number[]): { title: string; x: number } {
  const inside = items(content).filter((i) => {
    const middle = i.transform[5] + i.height / 3;
    return i.str.trim() && middle > y1 && middle < y2 && i.transform[4] < x2 && i.transform[4] + i.width > x1;
  });
  return { title: inside.map((i) => i.str).join(' '), x: Math.min(...inside.map((i) => i.transform[4])) };
}

const tidyTitle = (s: string) =>
  s.replace(/\s+/g, ' ').replace(/[\s.…·_]*\b\d+\s*$/, '').replace(/^[\s.…]+|[\s.…*]+$/g, '').trim();

export interface ContentsPage { section: number; content: TextContent; links: PageLink[] }

/** Contents for a book without an outline, from a printed contents page whose lines are links. */
export async function linkedContents(
  pages: ContentsPage[], resolve: (dest: unknown) => Promise<Target | null>,
): Promise<Toc> {
  const rows: { title: string; x: number; to: Target }[] = [];
  for (const { content, links } of pages) {
    for (const link of links) {
      const to = link.dest ? await resolve(link.dest) : null;
      if (!to) continue;
      const { title, x } = label(content, link.rect);
      const last = rows.at(-1);
      // A long title is one link per line, all to the same place.
      if (last && last.to.section === to.section && last.to.offset === to.offset) last.title += ` ${title}`;
      else if (title.trim()) rows.push({ title, x, to });
    }
  }
  const entries = rows.map((r) => ({ ...r, title: tidyTitle(r.title) })).filter((r) => /\p{L}/u.test(r.title));
  // Contents list the book in order. Links that jump about are something else, such as an index.
  const ordered = entries.filter((e, i) => !i || e.to.section >= entries[i - 1].to.section).length;
  if (entries.length < 3 || ordered < entries.length * 0.9) return [];
  const levels: number[] = [];
  for (const x of entries.map((e) => e.x).sort((a, b) => a - b)) if (!levels.length || x > levels.at(-1)! + 4) levels.push(x);
  return entries.map(({ title, x, to }) => ({ depth: levels.findLastIndex((l) => l <= x), title, ...to }));
}

/** Draws the words of a page with spaces where they stand in print, to show rows and columns. */
export function sketch(content: TextContent): string {
  const bits = content.items.flatMap((i) => ('str' in i && i.str.trim() ? [{ text: i.str.trimEnd(), x: i.transform[4], y: i.transform[5], width: i.width, size: i.height || 10 }] : []));
  if (!bits.length) return '';
  const widths = bits.map((b) => b.width / b.text.length).filter((w) => w > 0).sort((a, b) => a - b);
  const letter = widths[Math.floor(widths.length / 2)] || 5;
  const left = Math.min(...bits.map((b) => b.x));
  const rows: (typeof bits)[] = [];
  for (const b of bits.sort((a, c) => c.y - a.y)) {
    const row = rows.at(-1);
    if (row && row[0].y - b.y < b.size * 0.45) row.push(b);
    else rows.push([b]);
  }
  return rows.map((row) => row.sort((a, b) => a.x - b.x).reduce((line, b) => {
    const at = Math.min(240, Math.round((b.x - left) / letter));
    return line.padEnd(Math.max(at, line && !/^\s/.test(b.text) ? line.length + (at > line.length + 1 ? 1 : 0) : 0)) + b.text;
  }, '')).join('\n');
}
