import { expect, test } from 'vitest';
import { readLayout, type PageInput } from './pdf-layout';
import { pageText, type TextContent } from './pdf-text';

/** A page from lines of [text, x, y, size]. Letters are half as wide as they are high. */
function page(lines: [string, number, number, number][]): PageInput {
  const items = lines.map(([str, x, y, size]) => ({
    str, dir: 'ltr', transform: [size, 0, 0, size, x, y], width: str.length * size * 0.5, height: size, fontName: 'f', hasEOL: true,
  }));
  const content = { items, styles: { f: { fontFamily: 'serif', ascent: 0.8, descent: -0.2, vertical: false } }, lang: null } as unknown as TextContent;
  return { content, view: [0, 0, 400, 600], fonts: {}, pictures: [], drawings: [], colours: [], links: [] } as unknown as PageInput;
}

test('joins a paragraph over a page break and finds the heading', () => {
  const full = 'words that fill up the whole line of the page';
  const input = [
    page([['A title', 50, 550, 18], ...[0, 1, 2, 3].map((i): [string, number, number, number] => [full, 50, 510 - i * 14, 12])]),
    page([['and the end of it.', 50, 550, 12], [full, 70, 536, 12], ['last.', 50, 522, 12]]),
  ];
  const texts = input.map((p) => pageText(p.content));
  const { blocks } = readLayout(input, texts, []);
  const words = blocks.map((b) => b.runs.map(([p, a, z]) => texts[p].slice(a, z).trim()));
  expect(blocks[0].kind).toBe('heading');
  expect(words[0]).toEqual(['A title']);
  expect(words[1]).toEqual([full, full, full, full, 'and the end of it.']);
  expect(blocks[1].kind).toBe('p');
});
