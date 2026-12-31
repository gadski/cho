// What cho does on the strip between the buttons and the text. An act is a list of steps, and
// `Roam.svelte` plays them one after the other. Everything here is plain numbers, so tests can check it.

export type Pose =
  | 'sit' | 'watch' | 'walk' | 'run' | 'leap' | 'bamboo' | 'ramen' | 'drink' | 'full'
  | 'curl' | 'roll' | 'back' | 'dizzy' | 'nap' | 'nose' | 'inhale' | 'sneeze';

/** A point on the strip in pixels, from its left end and its top. */
export type Point = readonly [x: number, y: number];
export interface Step {
  pose: Pose;
  ms: number;
  /** Where the panda is at the end of the step. Without it the panda stays. */
  to?: number;
  /** The way of the butterfly during the step, in even pieces of time. */
  fly?: Point[];
}

/** The size of the panda, and of the strip that is kept free of text and buttons. */
export const WIDE = 50;
export const TALL = 40;
/** Free space at the ends of the strip. */
export const END = 16;

type Random = () => number;
const between = (random: Random, least: number, most: number) => least + random() * (most - least);
const clamp = (x: number, width: number) => Math.min(Math.max(x, END), Math.max(END, width - WIDE - END));

/** A place at least `least` and at most `most` away, on the side with room for it. */
function away(x: number, width: number, least: number, most: number, random: Random): number {
  const far = between(random, least, most);
  const right = clamp(x + far, width);
  const left = clamp(x - far, width);
  const [roomRight, roomLeft] = [right - x, x - left];
  if (Math.min(roomRight, roomLeft) >= least) return random() < 0.5 ? right : left;
  return roomRight > roomLeft ? right : left;
}

const walk = (from: number, to: number): Step => ({ pose: 'walk', to, ms: Math.abs(to - from) / 0.022 });

/** The butterfly flutters along, a little up and a little down. */
function flutter(from: Point, to: Point, random: Random): Point[] {
  const pieces = Math.max(3, Math.round(Math.abs(to[0] - from[0]) / 22));
  return Array.from({ length: pieces + 1 }, (_, i) => {
    const t = i / pieces;
    const swing = i === 0 || i === pieces ? 0 : (i % 2 ? -1 : 1) * between(random, 3, 7);
    return [from[0] + (to[0] - from[0]) * t, Math.max(3, from[1] + (to[1] - from[1]) * t + swing)] as const;
  });
}

type Act = (x: number, width: number, random: Random) => Step[];

const TUMBLE: Step[] = [{ pose: 'back', ms: 3200 }, { pose: 'dizzy', ms: 2600 }];

export const ACTS = {
  stroll: (x, width, random) => [walk(x, away(x, width, 90, 420, random))],
  bamboo: () => [{ pose: 'bamboo', ms: 11_000 }],
  ramen: () => [{ pose: 'ramen', ms: 9_000 }, { pose: 'drink', ms: 2600 }, { pose: 'full', ms: 3400 }],
  nap: () => [{ pose: 'nap', ms: 14_000 }, { pose: 'watch', ms: 1200 }],
  roll(x, width, random) {
    // Whole turns, so that it lands the right way up, and then falls over all the same.
    const turn = Math.PI * TALL * 0.8;
    const to = away(x, width, turn, turn * 4, random);
    const turns = Math.max(1, Math.floor(Math.abs(to - x) / turn));
    const end = clamp(x + Math.sign(to - x) * turns * turn, width);
    return [{ pose: 'curl', ms: 700 }, { pose: 'roll', to: end, ms: 900 + turns * 650 }, ...TUMBLE];
  },
  sneeze: (x, width, random) => [
    { pose: 'inhale', ms: 1900 },
    { pose: 'sneeze', to: away(x, width, 24, 34, random), ms: 700 },
    ...TUMBLE,
  ],
  chase(x, width, random) {
    const to = away(x, width, 160, 380, random);
    const way = Math.sign(to - x) || 1;
    const mid = x + (to - x) * 0.55;
    // The butterfly keeps ahead, but stays over the strip.
    const ahead = (at: number): Point => [Math.min(Math.max(at + WIDE / 2 + way * 44, 8), width - 8), 12];
    const speed = 0.05;
    const middle = to + WIDE / 2;
    return [
      { pose: 'watch', ms: 2400, fly: flutter([Math.min(Math.max(ahead(x)[0] + way * 90, 8), width - 8), 3], ahead(x), random) },
      { pose: 'run', to: mid, ms: Math.abs(mid - x) / speed, fly: flutter(ahead(x), ahead(mid), random) },
      { pose: 'leap', to: clamp(mid + way * 26, width), ms: 750, fly: flutter(ahead(mid), ahead(clamp(mid + way * 26, width)), random) },
      { pose: 'run', to, ms: Math.max(400, Math.abs(to - mid - way * 26) / speed), fly: flutter(ahead(clamp(mid + way * 26, width)), ahead(to), random) },
      { pose: 'watch', ms: 1800, fly: flutter(ahead(to), [middle, 19], random) },
      // It sits down on the nose.
      { pose: 'nose', ms: 2200, fly: [[middle, 19], [middle, 19]] },
      { pose: 'inhale', ms: 1700, fly: [[middle, 19], [middle, 18], [middle, 17]] },
      { pose: 'sneeze', to: clamp(to - way * 26, width), ms: 700, fly: flutter([middle, 17], [middle + way * 70, 0], random) },
      ...TUMBLE,
    ];
  },
} satisfies Record<string, Act>;
export type ActName = keyof typeof ACTS;

/** Between two funny acts comes a quiet one, so that the strip is no circus. */
export const QUIET: Partial<Record<ActName, number>> = { stroll: 5, bamboo: 3, nap: 1 };
const FUNNY: Partial<Record<ActName, number>> = { roll: 3, ramen: 3, chase: 3, sneeze: 1 };

/** What comes after what was last done, by weight and never the same twice in a row. */
export function choose(before: ActName | null, funnyBefore: ActName | null, random: Random = Math.random): ActName {
  const quiet = before === null || !(before in QUIET) || random() < 0.4;
  const last = quiet ? before : funnyBefore;
  const from = (Object.entries(quiet ? QUIET : FUNNY) as [ActName, number][]).filter(([name]) => name !== last);
  let at = random() * from.reduce((sum, [, weight]) => sum + weight, 0);
  return (from.find(([, weight]) => (at -= weight) < 0) ?? from[0])[0];
}

/** How long it sits still before the next act. */
export const pause = (random: Random = Math.random) => between(random, 5_000, 12_000);
/** On one page for this long, the reader is probably away. Then the panda sleeps without moving. */
export const AWAY = 4 * 60_000;
