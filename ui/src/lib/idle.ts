// The small things the panda does in its sleep. Each is short and plays once, with a long pause
// after it, so nothing moves for most of the time a page is read.

/** How long each move lasts in milliseconds, and how often it comes up compared with the others. */
export const MOVES = {
  ear: { time: 900, weight: 3 },
  peek: { time: 2800, weight: 3 },
  nod: { time: 3600, weight: 2 },
  yawn: { time: 2600, weight: 2 },
  knead: { time: 2600, weight: 2 },
  bubble: { time: 5200, weight: 1 },
} as const;
export type Move = keyof typeof MOVES;

/** The pause before the first move on a page, and between moves: at least, at most. */
const FIRST = [8_000, 16_000] as const;
const PAUSE = [25_000, 50_000] as const;
/** After this many moves on one page the reader is probably away, and the panda sleeps on. */
export const MOST = 5;

let last: Move | null = null;

/** Picks a move by weight, never the same one twice in a row. */
export function pick(random = Math.random): Move {
  const names = (Object.keys(MOVES) as Move[]).filter((name) => name !== last);
  let at = random() * names.reduce((sum, name) => sum + MOVES[name].weight, 0);
  last = names.find((name) => (at -= MOVES[name].weight) < 0) ?? names[0];
  return last;
}

/** Plays moves until the returned function is called. `show` gets null when a move is over. */
export function idle(show: (move: Move | null) => void): () => void {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return () => {};
  let timer: ReturnType<typeof setTimeout>;
  let played = 0;
  const wait = ([least, most]: readonly [number, number]) => {
    timer = setTimeout(play, least + Math.random() * (most - least));
  };
  function play() {
    const move = pick();
    if (!document.hidden) show(move);
    timer = setTimeout(() => {
      show(null);
      if (++played < MOST) wait(PAUSE);
    }, MOVES[move].time);
  }
  wait(FIRST);
  return () => {
    clearTimeout(timer);
    show(null);
  };
}
