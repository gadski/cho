import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { TextMap } from './anchors';
import type { Highlight } from './api';
import { flash, paint, toLines } from './view';

// jsdom has no highlights. WebKit redraws the text when a range leaves a highlight, but not when the
// highlight itself is replaced or deleted, so what counts is that the same object loses its ranges.
class FakeHighlight extends Set<Range> { priority = 0; }

const saved = (start: number, end: number) => ({ section: 0, start, end }) as Highlight;

describe('painting highlights', () => {
  let registry: Map<string, FakeHighlight>;
  let win: Window;
  let map: TextMap;
  const texts = (name: string) => [...registry.get(name)!].map(String);
  beforeEach(() => {
    vi.useFakeTimers();
    registry = new Map();
    win = { CSS: { highlights: registry }, Highlight: FakeHighlight } as unknown as Window;
    document.body.innerHTML = '<p>One. Two.</p>';
    map = new TextMap(document.body);
  });
  afterEach(() => void vi.useRealTimers());

  it('takes a deleted highlight out of the one on screen', () => {
    const layers = [{ map, section: 0 }];
    paint(win, layers, [saved(0, 4), saved(5, 9)], null);
    const marks = registry.get('cho-mark');
    expect(texts('cho-mark')).toEqual(['One.', 'Two.']);
    paint(win, layers, [saved(5, 9)], null);
    expect(registry.get('cho-mark')).toBe(marks);
    expect(texts('cho-mark')).toEqual(['Two.']);
    paint(win, layers, [], null);
    expect(registry.get('cho-mark')).toBe(marks);
    expect(texts('cho-mark')).toEqual([]);
  });

  it('keeps the colour off a passage that only has a comment', () => {
    paint(win, [{ map, section: 0 }], [{ ...saved(0, 4), color: 'none' }, saved(5, 9)], null);
    expect(texts('cho-mark')).toEqual(['Two.']);
  });

  it('leaves the line beside a note on the page as it is', () => {
    paint(win, [{ map, section: 0 }], [{ ...saved(0, 4), color: 'page-left' }, saved(5, 9)], null);
    expect(texts('cho-mark')).toEqual(['Two.']);
  });

  it('ends a flash by emptying it, and gives a second flash its full time', () => {
    flash(win, map.range({ start: 0, end: 4 }));
    const mark = registry.get('cho-flash');
    vi.advanceTimersByTime(1000);
    flash(win, map.range({ start: 5, end: 9 }));
    vi.advanceTimersByTime(1000);
    expect(texts('cho-flash')).toEqual(['Two.']);
    vi.advanceTimersByTime(1000);
    expect(registry.get('cho-flash')).toBe(mark);
    expect(texts('cho-flash')).toEqual([]);
  });
});

describe('lines of a passage', () => {
  const box = (left: number, top: number, right: number, bottom: number) => ({ left, top, right, bottom });

  it('joins the words of a line, also a small raised number', () => {
    const lines = toLines([box(0, 0, 50, 20), box(50, 0, 58, 9), box(58, 0, 100, 20), box(0, 30, 40, 50)]);
    expect(lines.map((l) => [l.left, l.right, l.top, l.bottom])).toEqual([[0, 100, 0, 20], [0, 40, 30, 50]]);
  });

  it('keeps two columns apart', () => {
    expect(toLines([box(0, 0, 100, 20), box(200, 0, 300, 20)])).toHaveLength(2);
  });
});
