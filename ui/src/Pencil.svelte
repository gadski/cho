<script lang="ts">
  // The reader's notes, as if written into the book: a wavy line under the sentence, the words in the margin
  // and an arrow between them.
  import { BARE, type Highlight } from './lib/api';
  import { MARGIN_GAP } from './lib/design';
  import { arrow, grain, linesEach, random, stack, underline } from './lib/pencil';
  import type { BookView, Passage } from './lib/view';

  interface Stretch { top: number; bottom: number }
  let { view, notes, drawn, margin, top, editing, covered, written = $bindable(), open }: {
    view: BookView;
    notes: Highlight[];
    /** Changes when the text has a new place. */
    drawn: number;
    /** Left edge of the margin in the window, or null without one. Then there are only the lines. */
    margin: number | null;
    /** The panda rests above this, measured on the sheet. */
    top: number;
    /** The note that is open in its window, which shows the words. */
    editing: string | null;
    /** What a menu covers of the margin, in the window. */
    covered: Stretch | null;
    /** Where the words are, in the window. */
    written: Stretch[];
    open: (h: Highlight) => void;
  } = $props();

  const LINE = 26;
  const GAP = 14;
  /** Room for the arrow between the margin and the words. */
  const INDENT = 30;
  /** An arrow longer than this beside a short last line would look like a crossed-out line. It then stops at the margin. */
  const FAR = 240;
  const WIDTH = 316 - INDENT;

  const found = $derived.by(() => {
    void drawn;
    return notes
      .filter((h) => h.note || h.color === BARE)
      .map((h) => ({ h, passage: view.passage(h) }))
      .filter((f): f is { h: Highlight; passage: Passage } => !!f.passage);
  });
  /** The heights of the whole notes, by their words. */
  let tall = $state<Record<string, number>>({});

  const words = $derived.by(() => {
    if (margin === null) return [];
    const list = found
      .filter(({ h, passage }) => h.note && passage.begins)
      .sort((a, b) => a.passage.lines[0].middle - b.passage.lines[0].middle || a.h.start - b.h.start);
    const left = margin - view.sheet.getBoundingClientRect().left;
    const lines = list.map(({ h }) => Math.max(1, Math.round((tall[h.id] ?? LINE) / LINE)));
    const max = linesEach(lines, view.room === null ? Infinity : view.room - top, LINE, GAP);
    const heights = lines.map((l) => Math.min(l, max) * LINE);
    const tops = stack(list.map(({ passage }, i) => ({ at: passage.lines[0].middle - LINE / 2, tall: heights[i] })), top, view.room ?? Infinity, GAP);
    return list.map(({ h, passage }, i) => {
      const rand = random(`${h.id} arrow`);
      const y = tops[i] + LINE / 2;
      // It points at the line of the sentence that is nearest, and prefers one that reaches the margin.
      const cost = (l: Passage['lines'][number]) => Math.abs(l.middle - y) + (l.edge - l.right > 4 ? 40 : 0);
      const line = passage.lines.slice(0, 6).reduce((best, l) => (cost(l) < cost(best) ? l : best));
      return {
        h, top: tops[i], height: heights[i], cut: lines[i] > max,
        left: left + MARGIN_GAP + INDENT,
        tilt: (rand() - 0.6) * 1.6,
        arrow: arrow({ x: left + MARGIN_GAP + INDENT - 7, y: y + 2 }, { x: left - line.edge > FAR ? left + 7 : Math.min(line.edge, left) + 7, y: line.middle }, left + 6, rand),
      };
    });
  });
  const lines = $derived(found.map(({ h, passage }) => {
    const rand = random(h.id);
    return { h, d: passage.lines.map((l) => underline(l, rand)).join('') };
  }));

  const inWindow = $derived.by(() => {
    void drawn;
    const y = view.sheet.getBoundingClientRect().top;
    return words.map((w) => ({ top: w.top + y, bottom: w.top + w.height + y }));
  });
  $effect(() => {
    written = inWindow;
  });
  const hidden = (id: string, i: number) =>
    id === editing || (!!covered && inWindow[i].top < covered.bottom + 6 && inWindow[i].bottom > covered.top - 6);

  function onSheet(node: HTMLElement) {
    view.sheet.append(node);
  }
</script>

<div class="pencil" style:--grain={grain()} {@attach onSheet}>
  {#each lines as { h, d } (h.id)}<svg aria-hidden="true"><path {d} /></svg>{/each}
  {#each words as w, i (w.h.id)}
    {const away = $derived(hidden(w.h.id, i))}
    <svg class={[away && 'away']} aria-hidden="true"><path d={w.arrow} /></svg>
    <button class={['hand', away && 'away', w.cut && 'cut']} aria-label="Change the note: {w.h.note}" title={w.cut ? w.h.note : undefined}
      style="left:{w.left}px;top:{w.top}px;width:{WIDTH}px;max-height:{w.height}px;rotate:{w.tilt}deg" onclick={() => open(w.h)}>
      <span bind:offsetHeight={() => tall[w.h.id] ?? 0, (v) => { if (v) tall[w.h.id] = v; }}>{w.h.note}</span>
    </button>
  {/each}
</div>

<style>
  .pencil { pointer-events: none; }
  svg { position: absolute; top: 0; left: 0; width: 1px; height: 1px; overflow: visible; }
  path { fill: var(--pencil); opacity: 0.85; }
  button {
    position: absolute; display: block; padding: 0; border: 0; background: none; overflow: hidden; text-align: left; pointer-events: auto; cursor: pointer;
    transform-origin: 0 13px; -webkit-mask: var(--grain) 0 0 / 80px; mask: var(--grain) 0 0 / 80px;
  }
  button span { display: block; white-space: pre-wrap; overflow-wrap: anywhere; }
  button:hover { color: var(--ink); }
  /* The last line that fits fades out at its end. */
  .cut {
    -webkit-mask: linear-gradient(#000, #000) 0 0 / 100% calc(100% - 26px) no-repeat, linear-gradient(90deg, #000 70%, transparent) 0 100% / 100% 26px no-repeat;
    mask: linear-gradient(#000, #000) 0 0 / 100% calc(100% - 26px) no-repeat, linear-gradient(90deg, #000 70%, transparent) 0 100% / 100% 26px no-repeat;
  }
  .away { visibility: hidden; }
</style>
