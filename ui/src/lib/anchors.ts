// Converts between DOM places and text offsets. An offset counts UTF-16 units over all text
// nodes under a root, which is exactly how the Rust core counts.

import type { PagePlace } from './api';

export interface Span { start: number; end: number }

/** What the reader needs to know about the text on screen, in offsets of the book. */
export interface Places {
  readonly root: Element;
  readonly length: number;
  range(span: Span): Range | null;
  offset(node: Node, at: number): number;
  span(range: Range): Span;
  text(span: Span): string;
  rect(offset: number): DOMRect | null;
}

export class TextMap implements Places {
  readonly nodes: Text[] = [];
  private readonly starts: number[] = [];
  readonly length: number;

  constructor(readonly root: Element) {
    const walker = root.ownerDocument.createTreeWalker(root, 4 /* SHOW_TEXT */);
    let total = 0;
    for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null) {
      this.nodes.push(n);
      this.starts.push(total);
      total += n.data.length;
    }
    this.length = total;
  }

  /** Index of the text node that contains the character at `offset`. */
  private nodeAt(offset: number): number {
    let lo = 0;
    let hi = this.nodes.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (this.starts[mid] <= offset) lo = mid;
      else hi = mid - 1;
    }
    return lo;
  }

  range({ start, end }: Span): Range | null {
    if (!this.nodes.length || start >= end || start >= this.length) return null;
    const range = this.root.ownerDocument.createRange();
    const a = this.nodeAt(start);
    range.setStart(this.nodes[a], start - this.starts[a]);
    // Ends sit after the last character, so a range never spills into the next node.
    const b = this.nodeAt(Math.min(end, this.length) - 1);
    range.setEnd(this.nodes[b], Math.min(end, this.length) - this.starts[b]);
    return range;
  }

  offset(node: Node, at: number): number {
    if (node.nodeType === 3) {
      const i = this.nodes.indexOf(node as Text);
      if (i >= 0) return this.starts[i] + at;
    }
    // An element boundary: the first text node at or after it.
    const point = this.root.ownerDocument.createRange();
    point.setStart(node, at);
    let lo = 0;
    let hi = this.nodes.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (point.comparePoint(this.nodes[mid], 0) < 0) lo = mid + 1;
      else hi = mid;
    }
    return lo < this.nodes.length ? this.starts[lo] : this.length;
  }

  span(range: Range): Span {
    return {
      start: this.offset(range.startContainer, range.startOffset),
      end: this.offset(range.endContainer, range.endOffset),
    };
  }

  text({ start, end }: Span): string {
    let out = '';
    for (let i = this.nodeAt(start); i < this.nodes.length && this.starts[i] < end; i++) {
      out += this.nodes[i].data.slice(Math.max(0, start - this.starts[i]), end - this.starts[i]);
    }
    return out;
  }

  /** Box of the first visible character at or after `offset`; collapsed whitespace has none. */
  rect(offset: number): DOMRect | null {
    const range = this.root.ownerDocument.createRange();
    for (let i = this.nodeAt(offset), tries = 0; i < this.nodes.length && tries < 400; i++, tries++) {
      const node = this.nodes[i];
      for (let at = Math.max(0, offset - this.starts[i]); at < node.data.length; at++) {
        if (/\s/.test(node.data[at])) continue;
        range.setStart(node, at);
        range.setEnd(node, at + 1);
        const box = range.getClientRects()[0];
        if (box && (box.width || box.height)) return box;
        break; // The whole node is hidden.
      }
    }
    return null;
  }
}

/** The part of a section that is on a printed page, where the letters stand in lines. */
export class PageMap implements Places {
  readonly root: Element;
  readonly length: number;
  private readonly byBook: PagePlace['pieces'];

  constructor(private page: TextMap, private place: PagePlace) {
    this.root = page.root;
    this.length = place.end;
    this.byBook = [...place.pieces].sort((a, b) => a[1] - b[1]);
  }

  /** Whether any letter of a stretch of the page is in this section. */
  holds({ start, end }: Span): boolean {
    return this.place.pieces.some(([at, , len]) => at < end && at + len > start);
  }

  range({ start, end }: Span): Range | null {
    const inside = this.byBook.filter(([, offset, len]) => offset < end && offset + len > start);
    if (!inside.length) return null;
    const [a, b] = [inside[0], inside.at(-1)!];
    return this.page.range({ start: a[0] + Math.max(0, start - a[1]), end: b[0] + Math.min(b[2], end - b[1]) });
  }

  /** The place in the book of an offset on the page, or of the next letter that is in the book. */
  toBook(at: number): number {
    const piece = this.place.pieces.find(([from, , len]) => from + len > at);
    return piece ? piece[1] + Math.max(0, at - piece[0]) : this.place.end;
  }

  offset(node: Node, at: number): number { return this.toBook(this.page.offset(node, at)); }

  span(range: Range): Span {
    const { start, end } = this.page.span(range);
    const last = this.place.pieces.findLast(([from]) => from < end);
    return { start: this.toBook(start), end: last ? last[1] + Math.min(last[2], end - last[0]) : this.place.start };
  }

  text({ start, end }: Span): string {
    return this.place.text.slice(Math.max(0, start - this.place.start), Math.max(0, end - this.place.start));
  }

  rect(offset: number): DOMRect | null {
    const piece = this.byBook.find(([, from, len]) => from + len > offset);
    return piece ? this.page.rect(piece[0] + Math.max(0, offset - piece[1])) : null;
  }

  /** The paragraph around an offset, as far as it is on this page. */
  block(offset: number): Span {
    const { start, end, text } = this.place;
    const at = offset - start;
    const before = Math.max(text.lastIndexOf('\n', at - 1), text.lastIndexOf('\t', at - 1));
    const after = text.slice(at).search(/[\n\t]/);
    return { start: start + before + 1, end: after < 0 ? end : offset + after };
  }
}

/** Puts words together that were split at the end of a line, as `join_lines` in the core does. */
export function joinLines(text: string): string {
  return text.replace(/\u00AD(?:[ \t]*\n\s*)?/g, '').replace(/\u2011[ \t]*\n\s*/g, '-');
}

/** An initial or a short form, whose full stop does not end a sentence. */
const SHORT = /(?:^|[\s(«“".])(?:(?!I\.)\p{Lu}|Dr|Mr|Mrs|Ms|Prof|St|vs|Дж|Св|Ст|проф|напр|см|ср|рис|табл)\.\s*$/u;

/** A sentence does not end inside brackets, unless one was simply never closed. */
const openBracket = (s: string) => /\([^()]{0,200}$/.test(s);

/** Grows a span to the full sentences it touches, staying inside `within`. */
export function sentences(map: Places, span: Span, within: Span, lang?: string): Span {
  const text = map.text(within).replace(/\s/g, ' ');
  let segmenter: Intl.Segmenter;
  try {
    segmenter = new Intl.Segmenter(lang, { granularity: 'sentence' });
  } catch {
    segmenter = new Intl.Segmenter(undefined, { granularity: 'sentence' });
  }
  let start = span.start;
  let end = span.end;
  const parts: { index: number; segment: string }[] = [];
  // A question in brackets or a quote does not end the sentence around it: (“Really?”) and so on.
  const goesOn = (before: string, after: string) => /^[\s,;:–—-]*\p{Ll}/u.test(after) && /[?!.…][”"’'»)\]]+\s*$/.test(before);
  for (const { index, segment } of segmenter.segment(text)) {
    const last = parts.at(-1);
    if (last && (SHORT.test(last.segment) || openBracket(last.segment) || goesOn(last.segment, segment))) last.segment += segment;
    else parts.push({ index, segment });
  }
  for (const { index, segment } of parts) {
    const a = within.start + index;
    const b = a + segment.trimEnd().length;
    if (a <= span.start && span.start < a + segment.length) start = a;
    if (a < span.end && span.end <= a + segment.length) end = Math.max(end, b);
  }
  const lead = map.text({ start, end }).match(/^\s*/)![0].length;
  return { start: start + lead, end };
}
