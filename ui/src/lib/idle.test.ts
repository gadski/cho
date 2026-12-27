import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { idle, MOST, pick, type Move } from './idle';

const reduceMotion = (matches: boolean) => vi.stubGlobal('matchMedia', () => ({ matches }));

beforeEach(() => {
  vi.useFakeTimers();
  reduceMotion(false);
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it('never plays the same move twice in a row', () => {
  let before = pick();
  for (let i = 0; i < 300; i++) {
    const move = pick();
    expect(move).not.toBe(before);
    before = move;
  }
});

it('rests at least 25 seconds between moves, and stops after a few', () => {
  const seen: { move: Move | null; at: number }[] = [];
  idle((move) => seen.push({ move, at: Date.now() }));
  const start = Date.now();
  vi.advanceTimersByTime(60 * 60_000);
  const moves = seen.filter((s) => s.move);
  expect(moves).toHaveLength(MOST);
  expect(moves[0].at - start).toBeGreaterThanOrEqual(8_000);
  for (let i = 2; i < seen.length; i += 2) expect(seen[i].at - seen[i - 1].at).toBeGreaterThanOrEqual(25_000);
  expect(seen.at(-1)!.move).toBeNull();
  expect(vi.getTimerCount()).toBe(0);
});

it('stops at once, and never starts with Reduce Motion', () => {
  const show = vi.fn();
  idle(show)();
  expect(vi.getTimerCount()).toBe(0);
  reduceMotion(true);
  idle(show);
  expect(vi.getTimerCount()).toBe(0);
});
