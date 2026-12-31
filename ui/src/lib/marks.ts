// The words that the reader highlighted in their own notes. A note is stored as `one ==two three== four`, as many
// Markdown editors write it, so the marks need no place of their own and stay in the exported file.
import type { Span } from './anchors';

export interface Marked { text: string; marks: Span[] }

/** Not `a==b`, `x == y` or a mark that runs over the end of a line. */
const MARK = /(?<![\p{L}\p{M}\p{N}=])==(?![\s=])([^\n]*?[^\s=])==(?![\p{L}\p{M}\p{N}=])/gu;
const LETTER = /[\p{L}\p{M}\p{N}]/u;

export function parse(note: string): Marked {
  const marks: Span[] = [];
  let text = '';
  let done = 0;
  for (const m of note.matchAll(MARK)) {
    text += note.slice(done, m.index);
    marks.push({ start: text.length, end: text.length + m[1].length });
    text += m[1];
    done = m.index + m[0].length;
  }
  return { text: text + note.slice(done), marks };
}

export function format(text: string, marks: Span[]): string {
  const { text: trimmed, marks: kept } = trim(text, marks);
  let out = '';
  let done = 0;
  for (const { start, end } of kept) {
    out += `${trimmed.slice(done, start)}==${trimmed.slice(start, end)}==`;
    done = end;
  }
  out += trimmed.slice(done);
  // Text with `==` of its own can make a mark unreadable. The words matter more than their marks.
  return parse(out).text === trimmed ? out : trimmed;
}

function trim(text: string, marks: Span[]): Marked {
  const lead = text.length - text.trimStart().length;
  return { text: text.trim(), marks: tidy(text, marks).map((m) => ({ start: m.start - lead, end: m.end - lead })) };
}

/** Whole words in order, one mark for each line, without overlaps. */
export function tidy(text: string, marks: Span[]): Span[] {
  const inWord = (at: number) => at > 0 && at < text.length && LETTER.test(text[at - 1]) && LETTER.test(text[at]);
  const pieces = marks.flatMap(({ start, end }) => {
    if (start >= end) return [];
    while (inWord(start)) start--;
    while (inWord(end)) end++;
    return [...text.slice(start, end).matchAll(/[^\n]+/g)].flatMap((line) => {
      const words = line[0].trim();
      if (!words) return [];
      const from = start + line.index + line[0].indexOf(words);
      return [{ start: from, end: from + words.length }];
    });
  }).sort((a, b) => a.start - b.start);
  const out: Span[] = [];
  for (const m of pieces) {
    const last = out.at(-1);
    if (last && !/[^ \t]/.test(text.slice(last.end, m.start))) last.end = Math.max(last.end, m.end);
    else out.push({ ...m });
  }
  return out;
}

/** True when every word in `span` is highlighted. */
export function covered(text: string, marks: Span[], span: Span): boolean {
  const parts = tidy(text, [span]);
  return parts.length > 0 && parts.every((p) => marks.some((m) => m.start <= p.start && m.end >= p.end));
}

/** Highlights the words in `span`, or takes that away if all of them are highlighted. */
export function toggle(text: string, marks: Span[], span: Span): Span[] {
  if (!covered(text, marks, span)) return tidy(text, [...marks, span]);
  const [first, last] = [tidy(text, [span])[0], tidy(text, [span]).at(-1)!];
  return tidy(text, marks.flatMap((m) => [
    { start: m.start, end: Math.min(m.end, first.start) },
    { start: Math.max(m.start, last.end), end: m.end },
  ]));
}

/** Moves the marks after the text was edited. The caret stands behind what was typed. */
export function edited(before: string, after: string, caret: number, marks: Span[]): Span[] {
  let tail = 0;
  while (tail < Math.min(before.length, after.length - caret) && before.at(-1 - tail) === after.at(-1 - tail)) tail++;
  let from = 0;
  while (from < Math.min(before.length, after.length) - tail && before[from] === after[from]) from++;
  const [until, moved] = [before.length - tail, after.length - before.length];
  return tidy(after, marks.flatMap(({ start, end }) => {
    if (start >= from && end <= until && until > from) return [];
    return [{
      start: start >= until ? start + moved : Math.min(start, from),
      end: end >= until && end > from ? end + moved : Math.min(end, from),
    }];
  }));
}

/** The text in pieces, to show it. */
export function pieces({ text, marks }: Marked): { text: string; on: boolean }[] {
  const out: { text: string; on: boolean }[] = [];
  let done = 0;
  for (const { start, end } of marks) {
    if (start > done) out.push({ text: text.slice(done, start), on: false });
    out.push({ text: text.slice(start, end), on: true });
    done = end;
  }
  if (done < text.length) out.push({ text: text.slice(done), on: false });
  return out;
}
