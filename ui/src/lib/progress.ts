// How far the reader is: in the chapter, in the book, and by page number.
import type { Pos, SectionInfo } from './api';

/** Letters on one page of a book that has no pages of its own. A little less than a screen of medium text, so that a turn nearly always brings a new number. */
export const PAGE_LETTERS = 1000;

export const earlier = (a: Pos, b: Pos) => a.section < b.section || (a.section === b.section && a.offset < b.offset);

/** The number of letters between two places. With `mainOnly`, notes, index and the like do not count. */
export function letters(sections: SectionInfo[], from: Pos, to: Pos, mainOnly = false): number {
  let sum = 0;
  for (let i = from.section; i <= to.section && i < sections.length; i++) {
    const s = sections[i];
    if (mainOnly && !s.main) continue;
    sum += (i === to.section ? to.offset : s.len) - (i === from.section ? from.offset : 0);
  }
  return sum;
}

/** How much of a stretch lies before `here`, from 0 to 1. */
export function share(sections: SectionInfo[], from: Pos, to: Pos, here: Pos, mainOnly = false): number {
  // In a scan no section has letters. Its sections are pages, so each counts the same.
  const some = sections.some((s) => s.len > 0);
  const count = (end: Pos) => (some ? letters(sections, from, end, mainOnly) : Math.min(end.section, sections.length) - from.section);
  const all = count(to);
  const done = some ? count(here) : count(here) + 1;
  return all > 0 ? Math.min(1, Math.max(0, done / all)) : 0;
}

/** A whole percentage that says 100 only at the end. */
export const percent = (part: number) => (part >= 1 ? 100 : Math.min(99, Math.round(part * 100)));

/**
 * The number of the page that holds a place. `starts` says where the printed pages begin, if the book has them.
 * Other books are counted in letters, so a page keeps its number when the text size or the window changes.
 */
export function pageAt(sections: SectionInfo[], starts: Pos[], at: Pos, atEnd: boolean): { page: number; pages: number } {
  if (starts.length) return { page: Math.max(1, starts.findLastIndex((s) => !earlier(at, s)) + 1), pages: starts.length };
  const first = { section: 0, offset: 0 };
  const pages = Math.max(1, Math.ceil(letters(sections, first, { section: sections.length, offset: 0 }) / PAGE_LETTERS));
  // A large window shows more than one page at once, and must still come to the last number.
  return { page: atEnd ? pages : Math.min(pages, Math.floor(letters(sections, first, at) / PAGE_LETTERS) + 1), pages };
}
