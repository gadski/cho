// Draws like a pencil: lines that waver, change their width and never repeat, but look the same each time.
import type { Line } from './view';

export interface Point { x: number; y: number }
export type Random = () => number;

/** Numbers from 0 to 1 that depend only on `seed`, so a note keeps its look on every page turn. */
export function random(seed: string): Random {
  let a = 2166136261;
  for (let i = 0; i < seed.length; i++) a = Math.imul(a ^ seed.charCodeAt(i), 16777619);
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** A slow wave from -1 to 1 without a period that the eye could find. */
function waver(rand: Random, length: number): (at: number) => number {
  const [a, b, c] = [rand(), rand(), rand()].map((r) => r * Math.PI * 2);
  const wave = length * (0.85 + 0.3 * rand());
  return (at) => {
    const t = (at / wave) * Math.PI * 2;
    return 0.6 * Math.sin(t + a) + 0.28 * Math.sin(t * 0.43 + b) + 0.12 * Math.sin(t * 2.3 + c);
  };
}

const n = (v: number) => v.toFixed(1);

/** The outline of one pencil line through `points`: a filled shape, because its width changes with the pressure. */
export function stroke(points: Point[], rand: Random, width = 1.7): string {
  const press = waver(rand, 70);
  const left: Point[] = [];
  const right: Point[] = [];
  let at = 0;
  points.forEach((p, i) => {
    const [a, b] = [points[Math.max(0, i - 1)], points[Math.min(points.length - 1, i + 1)]];
    const length = Math.hypot(b.x - a.x, b.y - a.y) || 1;
    if (i) at += Math.hypot(p.x - a.x, p.y - a.y);
    // The pencil comes down and leaves the paper with less pressure.
    const end = Math.min(1, 0.35 + Math.min(i, points.length - 1 - i) * 0.35);
    const half = (width / 2) * end * (1 + 0.32 * press(at) + 0.16 * (rand() - 0.5));
    const [nx, ny] = [(-(b.y - a.y) / length) * half, ((b.x - a.x) / length) * half];
    left.push({ x: p.x + nx, y: p.y + ny });
    right.push({ x: p.x - nx, y: p.y - ny });
  });
  const around = [...left, ...right.reverse()];
  let d = `M${n(around[0].x)} ${n(around[0].y)}`;
  for (let i = 1; i < around.length; i++) {
    const [p, q] = [around[i], around[(i + 1) % around.length]];
    d += `Q${n(p.x)} ${n(p.y)} ${n((p.x + q.x) / 2)} ${n((p.y + q.y) / 2)}`;
  }
  return `${d}Z`;
}

/** A wavy line under one line of text. */
export function underline(line: Line, rand: Random): string {
  const from = line.left - 1 - 3 * rand();
  const to = line.right + 1 + 4 * rand();
  const wave = waver(rand, 34);
  const drift = waver(rand, 260);
  const y = line.base + 5.6;
  const count = Math.max(3, Math.round((to - from) / 5));
  const points = Array.from({ length: count + 1 }, (_, i) => {
    const x = from + ((to - from) * i) / count;
    return { x, y: y + 1.8 * wave(x) + 0.8 * drift(x) };
  });
  return stroke(points, rand);
}

/**
 * An arrow from a note to its sentence. It bends in the margin, as far as `edge`, and is level where it runs
 * beside the text, so it never crosses the lines above and below. From the left margin it is drawn in a mirror.
 */
export function arrow(from: Point, to: Point, edge: number, rand: Random): string {
  const way = from.x < to.x ? -1 : 1;
  const mirror = (p: Point) => ({ x: p.x * way, y: p.y });
  const draw = (points: Point[], width: number) => stroke(points.map(mirror), rand, width);
  [from, to, edge] = [mirror(from), mirror(to), edge * way];
  const turn = Math.max(to.x, Math.min(edge, from.x - 14));
  const reach = from.x - turn;
  // A level arrow still gets a bow, or it looks like a ruler made it.
  const bow = (rand() < 0.5 ? -1 : 1) * (7 + 4 * rand());
  const flat = Math.abs(from.y - to.y) < 14 ? bow : 0;
  const [a, b, c, d] = [from, { x: from.x - reach * 0.55, y: from.y + flat }, { x: turn + reach * 0.5, y: to.y + flat }, { x: turn, y: to.y }];
  const points: Point[] = [];
  const steps = Math.max(6, Math.round(Math.hypot(reach, from.y - to.y) / 6));
  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    const [p, q, r, s] = [(1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3];
    points.push({ x: p * a.x + q * b.x + r * c.x + s * d.x, y: p * a.y + q * b.y + r * c.y + s * d.y });
  }
  const wave = waver(rand, 60);
  for (let x = turn - 6; x > to.x + 3; x -= 6) points.push({ x, y: to.y + 0.8 * wave(x) });
  if (turn > to.x) points.push(to);

  // The head follows the last bit of the line.
  const back = points[Math.max(0, points.length - 3)];
  const angle = Math.atan2(back.y - to.y, back.x - to.x);
  const barb = (side: number) => {
    const turned = angle + side * (0.48 + 0.16 * rand());
    const long = 9 + 3 * rand();
    const end = { x: to.x + Math.cos(turned) * long, y: to.y + Math.sin(turned) * long };
    const mid = { x: (to.x + end.x) / 2 + rand() - 0.5, y: (to.y + end.y) / 2 + rand() - 0.5 };
    return draw([to, mid, end], 1.9);
  };
  return draw(points, 1.6) + barb(1) + barb(-1);
}

/**
 * Puts notes under one another between `top` and `bottom`, each as near to its sentence as the others allow.
 * `wanted` runs from the top of the page down.
 */
export function stack(wanted: { at: number; tall: number }[], top: number, bottom: number, gap: number): number[] {
  const places: number[] = [];
  let free = top;
  for (const { at, tall } of wanted) {
    places.push(Math.max(free, at));
    free = places.at(-1)! + tall + gap;
  }
  let limit = bottom;
  for (let i = places.length - 1; i >= 0 && places[i] + wanted[i].tall > limit; i--) {
    places[i] = limit - wanted[i].tall;
    limit = places[i] - gap;
  }
  return places;
}

/** What decides on the margin for a note. */
export interface Choice {
  /** How far the sentence begins from the left edge of the text, and ends from the right one. */
  left: number; right: number;
  /** About how high the note is in each margin. */
  tall: { left: number; right: number };
}

/**
 * The margin for each note: the one that its sentence is nearer to. If a margin is too full, the notes that
 * mind least go to the other one while there is room.
 */
export function sides(notes: Choice[], room: { left: number; right: number }, gap: number): ('left' | 'right')[] {
  const chosen = notes.map((n) => (n.left < n.right ? 'left' : 'right') as 'left' | 'right');
  const used = (side: 'left' | 'right') => notes.reduce((sum, n, i) => (chosen[i] === side ? sum + n.tall[side] + gap : sum), 0);
  const easy = notes.map((_, i) => i).sort((a, b) => Math.abs(notes[a].left - notes[a].right) - Math.abs(notes[b].left - notes[b].right));
  for (const [full, other] of [['left', 'right'], ['right', 'left']] as const) {
    if (used(full) <= room[full]) continue;
    for (const i of easy) {
      if (chosen[i] !== full || used(other) + notes[i].tall[other] > room[other]) continue;
      chosen[i] = other;
      if (used(full) <= room[full]) break;
    }
  }
  return chosen;
}

/** How many lines each note may show so that all of them fit into `room`. */
export function linesEach(lines: number[], room: number, line: number, gap: number, most = 14): number {
  for (let max = most; max > 1; max--) {
    if (lines.reduce((sum, l) => sum + Math.min(l, max) * line + gap, -gap) <= room) return max;
  }
  return 1;
}

let made: string | undefined;
/** The grain of the paper, as a mask for everything the pencil draws. */
export function grain(): string {
  if (made !== undefined) return made;
  const size = 160;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = size;
  const c = canvas.getContext('2d');
  if (!c) return (made = 'none');
  const image = c.createImageData(size, size);
  const rand = random('paper');
  for (let i = 3; i < image.data.length; i += 4) image.data[i] = 255 * (1 - 0.6 * rand() ** 2.2);
  c.putImageData(image, 0, 0);
  return (made = `url(${canvas.toDataURL()})`);
}
