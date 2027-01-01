import { expect, test } from 'vitest';
import { letters, PAGE_LETTERS, pageAt, percent, share } from './progress';

const section = (len: number, main = true) => ({ path: '', len, main });
const at = (section: number, offset: number) => ({ section, offset });
const book = [section(3000), section(6000), section(1000, false)];

test('counts letters across sections, with or without the notes', () => {
  expect(letters(book, at(0, 1000), at(1, 500))).toBe(2500);
  expect(letters(book, at(0, 0), at(3, 0))).toBe(10000);
  expect(letters(book, at(0, 0), at(3, 0), true)).toBe(9000);
});

test('a chapter can begin in the middle of a section and end in another', () => {
  expect(share(book, at(0, 1000), at(1, 2000), at(0, 1000))).toBe(0);
  expect(share(book, at(0, 1000), at(1, 2000), at(1, 0))).toBe(0.5);
  expect(share(book, at(0, 1000), at(1, 2000), at(1, 2500))).toBe(1);
});

test('the pages of a scan count the same', () => {
  const scan = [section(0), section(0), section(0), section(0)];
  expect(share(scan, at(0, 0), at(4, 0), at(0, 0))).toBe(0.25);
  expect(share(scan, at(0, 0), at(4, 0), at(3, 0))).toBe(1);
  expect(share(scan, at(2, 0), at(4, 0), at(2, 0))).toBe(0.5);
});

test('says 100% only at the end', () => {
  expect(percent(0.999)).toBe(99);
  expect(percent(1)).toBe(100);
});

test('numbers the pages of a book without printed pages', () => {
  expect(pageAt(book, [], at(0, 0), false)).toEqual({ page: 1, pages: 10 });
  expect(pageAt(book, [], at(0, PAGE_LETTERS), false).page).toBe(2);
  expect(pageAt(book, [], at(1, 0), false).page).toBe(4);
  expect(pageAt(book, [], at(1, 5000), true).page).toBe(10);
  expect(pageAt([section(0)], [], at(0, 0), false)).toEqual({ page: 1, pages: 1 });
});

test('uses the printed pages of a PDF', () => {
  const starts = [at(0, 0), at(0, 900), at(1, 0), at(1, 0)];
  expect(pageAt(book, starts, at(0, 899), false)).toEqual({ page: 1, pages: 4 });
  expect(pageAt(book, starts, at(0, 900), false).page).toBe(2);
  // A page without text has the place of the next one.
  expect(pageAt(book, starts, at(1, 10), false).page).toBe(4);
});
