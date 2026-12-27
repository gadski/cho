// Converts between DOM places and text offsets. An offset counts UTF-16 units over all text
// nodes under a root, which is exactly how the Rust core counts.

export interface Span { start: number; end: number }

export class TextMap {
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

/** Puts words together that were split at the end of a line, as `join_lines` in the core does. */
export function joinLines(text: string): string {
  return text.replace(/\u00AD(?:[ \t]*\n\s*)?/g, '').replace(/\u2011[ \t]*\n\s*/g, '-');
}

/** An initial or a short form, whose full stop does not end a sentence. */
const SHORT = /(?:^|[\s(«“".])(?:(?!I\.)\p{Lu}|Dr|Mr|Mrs|Ms|Prof|St|vs|Дж|Св|Ст|проф|напр|см|ср|рис|табл)\.\s*$/u;

/** A sentence does not end inside brackets, unless one was simply never closed. */
const openBracket = (s: string) => /\([^()]{0,200}$/.test(s);

/** Grows a span to the full sentences it touches, staying inside `within`. */
export function sentences(map: TextMap, span: Span, within: Span, lang?: string): Span {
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
