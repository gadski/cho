import { describe, expect, it } from 'vitest';
import { arrow, linesEach, random, stack, underline } from './pencil';

const line = { left: 0, right: 300, base: 20, middle: 14, edge: 300 };

describe('the pencil', () => {
  it('draws a note the same way each time, and every note in its own way', () => {
    expect(underline(line, random('a'))).toBe(underline(line, random('a')));
    expect(underline(line, random('a'))).not.toBe(underline(line, random('b')));
  });

  it('never draws a broken path', () => {
    for (const edge of [310, 40]) {
      for (const y of [0, 14, 400]) expect(arrow({ x: 360, y }, { x: edge, y: 14 }, 310, random(`${edge} ${y}`))).not.toMatch(/NaN|Infinity/);
    }
    expect(underline({ ...line, right: 2 }, random('a'))).not.toMatch(/NaN|Infinity/);
  });
});

describe('notes in the margin', () => {
  it('stand beside their sentence when there is room', () => {
    expect(stack([{ at: 100, tall: 26 }, { at: 300, tall: 26 }], 50, 800, 14)).toEqual([100, 300]);
  });

  it('move down for the one above, and not above the top', () => {
    expect(stack([{ at: 10, tall: 52 }, { at: 60, tall: 26 }], 50, 800, 14)).toEqual([50, 116]);
  });

  it('move up at the end of the page', () => {
    expect(stack([{ at: 700, tall: 52 }, { at: 780, tall: 52 }], 50, 800, 14)).toEqual([682, 748]);
  });

  it('get shorter only when they do not all fit', () => {
    expect(linesEach([2, 10], 800, 26, 14)).toBe(14);
    expect(linesEach([2, 10], 26 * 6 + 14, 26, 14)).toBe(4);
  });
});
