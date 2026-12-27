import { describe, expect, it } from 'vitest';
import { linkedContents, pageText, paragraphs, type TextContent } from './pdf-text';

type Row = [text: string, x: number, y: number, size?: number];
const page = (rows: Row[]) =>
  ({ items: rows.map(([str, x, y, size = 12]) => ({ str, hasEOL: true, transform: [1, 0, 0, 1, x, y], width: str.length * 6, height: size })) }) as unknown as TextContent;

describe('paragraphs', () => {
  it('starts one at an indent, after a gap and at a change of size, but not inside a sentence', () => {
    const content = page([
      ['17', 500, 800],
      ['going on from the page before this one, with a hy-', 56, 780],
      ['phen, until it finally comes to its long awaited end.', 56, 766],
      ['A new paragraph starts with an indent and runs to the', 70, 752],
      ['Second line, which starts with a capital letter here.', 56, 738],
      ['A Heading', 56, 700, 16],
      ['The text under the heading, all the way to the margin', 56, 680],
    ]);
    const text = pageText(content);
    expect(paragraphs(content).map((s) => text.slice(s).split(/\s/)[0])).toEqual(['17', 'going', 'A', 'A', 'The']);
  });
});

describe('linkedContents', () => {
  const rows: Row[] = [['Chapter 1. Start 5', 60, 700], ['A long title that goes', 70, 686], ['on 7', 70, 672], ['Chapter 2 .... 12', 60, 658]];
  const targets = [5, 7, 7, 12];
  const links = rows.map(([, x, y], i) => ({ rect: [x, y - 3, 500, y + 11], dest: targets[i] }));
  const resolve = async (dest: unknown) => ({ section: dest as number, offset: 0 });

  it('reads titles, levels and places, and joins a title over two lines', async () => {
    expect(await linkedContents([{ section: 0, content: page(rows), links }], resolve)).toEqual([
      { depth: 0, title: 'Chapter 1. Start', section: 5, offset: 0 },
      { depth: 1, title: 'A long title that goes on', section: 7, offset: 0 },
      { depth: 0, title: 'Chapter 2', section: 12, offset: 0 },
    ]);
  });
  it('ignores links that do not follow the order of the book', async () => {
    const mixed = links.map((l, i) => ({ ...l, dest: [30, 2, 19, 4][i] }));
    expect(await linkedContents([{ section: 0, content: page(rows), links: mixed }], resolve)).toEqual([]);
  });
});
