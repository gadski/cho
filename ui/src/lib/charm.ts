// When the charm may speak first. The core limits it to two comments a chapter; this keeps the
// pauses between them, across all books.
const SETTLE = 2 * 60_000;
const PAUSE = 10 * 60_000;

const opened = Date.now();
let last = -Infinity;

export const charm = {
  mayGlow: () => Date.now() - opened >= SETTLE && Date.now() - last >= PAUSE,
  glowed: () => (last = Date.now()),
};
