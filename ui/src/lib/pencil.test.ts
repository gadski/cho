import { describe, expect, it } from 'vitest';
import { arrow, linesEach, random, sides, stack, underline } from './pencil';

const line = { left: 0, right: 300, base: 20, middle: 14, edge: 300, start: 0 };

describe('the pencil', () => {
  it('draws a note the same way each time, and every note in its own way', () => {
    expect(underline(line, random('a'))).toBe(underline(line, random('a')));
    expect(underline(line, random('a'))).not.toBe(underline(line, random('b')));
  });

  it('never draws a broken path', () => {
    for (const edge of [310, 40]) {
      for (const y of [0, 14, 400]) expect(arrow({ x: 360, y }, { x: edge, y: 14 }, 310, random(`${edge} ${y}`))).not.toMatch(/NaN|Infinity/);
    }
    expect(arrow({ x: 10, y: 80 }, { x: 60, y: 14 }, 55, random('left'))).not.toMatch(/NaN|Infinity/);
    expect(underline({ ...line, right: 2 }, random('a'))).not.toMatch(/NaN|Infinity/);
  });
});

describe('the margin for a note', () => {
  const note = (left: number, right: number, tall = 26) => ({ left, right, tall: { left: tall, right: tall } });
  const room = { left: 100, right: 100 };

  it('is the one that the sentence is nearer to', () => {
    expect(sides([note(0, 200), note(300, 10), note(0, 0)], room, 14)).toEqual(['left', 'right', 'right']);
  });

  it('is the other one when the first is full, for the note that minds least', () => {
    expect(sides([note(0, 300), note(0, 20), note(0, 200)], room, 14)).toEqual(['left', 'right', 'left']);
  });

  it('stays the same when both are full', () => {
    expect(sides([note(0, 300, 90), note(0, 200, 90), note(300, 0, 90)], room, 14)).toEqual(['left', 'left', 'right']);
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
