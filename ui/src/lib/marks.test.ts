import { expect, test } from 'vitest';
import { covered, edited, format, parse, pieces, tidy, toggle } from './marks';

const on = (text: string, words: string) => ({ start: text.indexOf(words), end: text.indexOf(words) + words.length });
const words = (text: string, marks: { start: number; end: number }[]) => marks.map((m) => text.slice(m.start, m.end));

test('marks are stored in the note and read back', () => {
  const text = 'Это про меня, and (read this) again';
  const note = format(text, [on(text, 'read this'), on(text, 'меня')]);
  expect(note).toBe('Это про ==меня==, and (==read this==) again');
  expect(parse(note)).toEqual({ text, marks: [on(text, 'меня'), on(text, 'read this')] });
  expect(pieces(parse('==a== b')).map((p) => [p.text, p.on])).toEqual([['a', true], [' b', false]]);
  expect(format('  so true \n', [{ start: 0, end: 12 }])).toBe('==so true==');
});

test('other equal signs stay as they are', () => {
  for (const note of ['a==b and c==d', 'x == y == z', '====', '== a ==', '==one\ntwo==', '']) expect(parse(note)).toEqual({ text: note, marks: [] });
  expect(format('see x== here', [{ start: 0, end: 7 }])).toBe('see x== here');
});

test('a mark takes whole words and one line at a time', () => {
  const text = 'read this again\nin spring';
  expect(words(text, tidy(text, [{ start: 6, end: 18 }]))).toEqual(['this again', 'in']);
  expect(parse(format(text, [{ start: 0, end: text.length }]))).toEqual({ text, marks: [{ start: 0, end: 15 }, { start: 16, end: 25 }] });
  expect(tidy(text, [{ start: 4, end: 5 }])).toEqual([]);
});

test('the same words again take the mark away', () => {
  const text = 'one two three';
  const all = toggle(text, toggle(text, [], on(text, 'one two')), on(text, 'three'));
  expect(words(text, all)).toEqual(['one two three']);
  expect(covered(text, all, on(text, 'two'))).toBe(true);
  expect(words(text, toggle(text, all, on(text, 'two')))).toEqual(['one', 'three']);
  expect(toggle(text, all, { start: 0, end: text.length })).toEqual([]);
});

test('marks follow their words while the note is edited', () => {
  const text = 'one two three';
  const two = [on(text, 'two')];
  const after = (next: string, caret: number) => words(next, edited(text, next, caret, two));
  expect(after('so one two three', 3)).toEqual(['two']);
  expect(after('one two, three', 8)).toEqual(['two']);
  expect(after('one twos three', 8)).toEqual(['twos']);
  expect(after('one a two three', 6)).toEqual(['two']);
  expect(after('one to three', 5)).toEqual(['to']);
  expect(after('one three', 4)).toEqual([]);
  expect(after('new', 3)).toEqual([]);
  expect(words('aab', edited('ab', 'aab', 1, [{ start: 0, end: 2 }]))).toEqual(['aab']);
});
