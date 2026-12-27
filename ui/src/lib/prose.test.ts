import { expect, test } from 'vitest';
import { parseProse } from './prose';

test('reads paragraphs, lists and code', () => {
  const blocks = parseProse('One **two** *three* `x_1*y`.\n\n- a\n- b\n\n1. c\n\n```\nx = 1\n```');
  expect(blocks.map((b) => b.kind)).toEqual(['text', 'list', 'list', 'code']);
  expect(blocks[0]).toMatchObject({ runs: [{ text: 'One ' }, { text: 'two', style: 'bold' }, { text: ' ' }, { text: 'three', style: 'italic' }, { text: ' ' }, { text: 'x_1*y', style: 'code' }, { text: '.' }] });
  expect(blocks[1]).toMatchObject({ ordered: false, items: [[{ text: 'a' }], [{ text: 'b' }]] });
});

test('leaves names and sums alone', () => {
  expect(parseProse('snake_case_name and 2 * 3 * 4')).toEqual([{ kind: 'text', runs: [{ text: 'snake_case_name and 2 * 3 * 4', style: '' }] }]);
});
