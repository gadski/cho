import { expect, test } from 'vitest';
import { shorten } from './meaning';

const entry = (...sizes: number[]) => ({
  headword: 'w', pronunciation: null,
  groups: sizes.map((n, g) => ({ part: `p${g}`, senses: Array.from({ length: n }, (_, i) => `${g}.${i}`) })),
});
const senses = (e: { groups: { senses: string[] }[] }[]) => e.map((x) => x.groups.map((g) => g.senses));

test('shows a sense of each part of speech first, then more of the first one', () => {
  const { entries, more } = shorten([entry(5, 2), entry(3)], 4);
  expect(senses(entries)).toEqual([[['0.0', '0.1'], ['1.0']], [['0.0']]]);
  expect(more).toBe(true);
});

test('leaves a short entry whole', () => {
  expect(shorten([entry(3, 1)], 4)).toEqual({ entries: [entry(3, 1)], more: false });
});

test('leaves out what has no room', () => {
  const { entries, more } = shorten([entry(1, 1, 1, 1, 1), entry(1)], 4);
  expect(senses(entries)).toEqual([[['0.0'], ['1.0'], ['2.0'], ['3.0']]]);
  expect(more).toBe(true);
});
