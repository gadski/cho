import { expect, it } from 'vitest';
import { ACTS, choose, END, QUIET, WIDE, type ActName, type Step } from './roam';

const names = Object.keys(ACTS) as ActName[];

it('never leaves the strip, in any window and from any place', () => {
  for (const width of [360, 560, 900, 1360, 2400]) {
    for (const name of names) {
      for (let i = 0; i < 200; i++) {
        const x = END + Math.random() * (width - WIDE - 2 * END);
        const steps: Step[] = ACTS[name](x, width, Math.random);
        for (const step of steps) {
          expect(step.ms).toBeGreaterThan(0);
          expect(step.ms).toBeLessThan(30_000);
          if (step.to !== undefined) {
            expect(step.to).toBeGreaterThanOrEqual(END);
            expect(step.to).toBeLessThanOrEqual(width - WIDE - END);
          }
          for (const [, y] of step.fly ?? []) expect(y).toBeGreaterThanOrEqual(0);
        }
      }
    }
  }
});

it('has a quiet act after each funny one, and repeats nothing at once', () => {
  let before: ActName | null = null;
  let funny: ActName | null = null;
  const seen = new Set<ActName>();
  for (let i = 0; i < 2000; i++) {
    const next: ActName = choose(before, funny);
    if (!(next in QUIET)) {
      expect(before && before in QUIET).toBe(true);
      expect(next).not.toBe(funny);
      funny = next;
    }
    expect(next).not.toBe(before);
    seen.add(next);
    before = next;
  }
  expect(seen.size).toBe(names.length);
});
