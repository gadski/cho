<script lang="ts">
  // The reader's notes, as if written into the book: a wavy line under the sentence, the words in the nearer margin
  // and an arrow between them.
  import { BARE, onPage, type Highlight, type Side } from './lib/api';
  import { MARGIN_GAP } from './lib/design';
  import { arrow, grain, linesEach, random, sides, stack, stroke, underline } from './lib/pencil';
  import type { BookView, Line, Passage } from './lib/view';
  import { covered as isMarked, format, parse, toggle, type Marked } from './lib/marks';
  import { TextMap, type Span } from './lib/anchors';
  import Words from './Words.svelte';

  interface Stretch { top: number; bottom: number }
  let { view, notes, drawn, margin, before, top, editing, covered, written = $bindable(), open, change }: {
    view: BookView;
    notes: Highlight[];
    /** Changes when the text has a new place. */
    drawn: number;
    /** Left edge of the right margin in the window, or null without one. Then there are only the lines. */
    margin: number | null;
    /** Where the text begins in the window. If there is enough room before it, notes also go there. */
    before: number;
    /** The panda rests in the right margin above this, measured on the sheet. */
    top: number;
    /** The note that is open in its window, which shows the words. */
    editing: string | null;
    /** What a menu covers of a margin, in the window. */
    covered: (Stretch & { side: Side }) | null;
    /** Where the words in the right margin are, in the window. */
    written: Stretch[];
    open: (h: Highlight) => void;
    /** Saves a note whose words were highlighted. */
    change: (h: Highlight, note: string) => void;
  } = $props();

  const LINE = 26;
  const GAP = 14;
  /** Room for the arrow between the margin and the words. */
  const INDENT = 30;
  /** An arrow longer than this beside a short last line would look like a crossed-out line. It then stops at the margin. */
  const FAR = 240;
  const WIDTH = 316 - INDENT;
  /** The left margin also has the arrow that turns the page. With less than `LEAST` for the words it stays empty. */
  const TURN = 62;
  const LEAST = 150;
  /** The last letter leans over the end of its line. */
  const PAD = 6;
  /** About the width of a letter. */
  const LETTER = 8.5;

  const found = $derived.by(() => {
    void drawn;
    return notes
      .filter((h) => h.note || h.color === BARE || onPage(h))
      .map((h) => ({ h, note: parse(h.note), passage: view.passage(h) }))
      .filter((f): f is { h: Highlight; note: Marked; passage: Passage } => !!f.passage);
  });
  /** The heights of the whole notes. */
  let tall = $state<Record<string, number>>({});
  /** The space that the longest line leaves empty. In the left margin the note moves over it, up to its arrow. */
  let slack = $state<Record<string, number>>({});
  function measure(node: HTMLElement, id: string) {
    const range = document.createRange();
    const look = () => {
      if (!node.offsetHeight) return;
      tall[id] = node.offsetHeight;
      range.selectNodeContents(node);
      const lines = [...range.getClientRects()];
      slack[id] = Math.max(0, Math.floor(node.offsetWidth - Math.max(...lines.map((l) => l.right)) + Math.min(...lines.map((l) => l.left))));
    };
    const size = new ResizeObserver(look);
    size.observe(node);
    void document.fonts.ready.then(look);
    return () => size.disconnect();
  }

  const words = $derived.by(() => {
    if (margin === null) return [];
    const list = found
      .filter(({ h, passage }) => h.note && passage.begins)
      .sort((a, b) => a.passage.lines[0].middle - b.passage.lines[0].middle || a.h.start - b.h.start);
    const origin = view.sheet.getBoundingClientRect().left;
    const [start, end] = [before - origin, margin - origin];
    const width = { left: Math.min(WIDTH, start - MARGIN_GAP - INDENT - TURN), right: WIDTH };
    const from = { left: 4, right: top };
    const bottom = view.room ?? Infinity;
    // The margin must not depend on the real height, which depends on the width of the margin.
    const guess = (text: string, side: 'left' | 'right') =>
      LINE * text.split('\n').reduce((sum, l) => sum + Math.max(1, Math.ceil((l.length * LETTER) / width[side])), 0);
    const chosen = width.left < LEAST ? list.map(() => 'right' as const) : sides(list.map(({ h, note, passage }) => ({
      // The reader chose the margin of a note on the page, so that one moves only when nothing else helps.
      left: onPage(h) ? (onPage(h) === 'left' ? 0 : 1e6) : passage.lines[0].left - start,
      right: onPage(h) ? (onPage(h) === 'right' ? 0 : 1e6) : end - passage.lines.at(-1)!.right,
      tall: { left: guess(note.text, 'left'), right: guess(note.text, 'right') },
    })), { left: bottom - from.left, right: bottom - from.right }, GAP);

    return (['left', 'right'] as const).flatMap((side) => {
      const here = list.filter((_, i) => chosen[i] === side);
      const lines = here.map(({ h }) => Math.max(1, Math.round((tall[h.id] ?? LINE) / LINE)));
      const max = linesEach(lines, bottom - from[side], LINE, GAP);
      const heights = lines.map((l) => Math.min(l, max) * LINE);
      const tops = stack(here.map(({ passage }, i) => ({ at: passage.lines[0].middle - LINE / 2, tall: heights[i] })), from[side], bottom, GAP);
      return here.map(({ h, note, passage }, i) => {
        const rand = random(`${h.id} arrow`);
        const y = tops[i] + LINE / 2;
        const gap = (l: Line) => (side === 'left' ? l.left - l.start : l.edge - l.right);
        // It points at the line of the sentence that is nearest, and prefers one that reaches the margin.
        const cost = (l: Line) => Math.abs(l.middle - y) + (gap(l) > 4 ? 40 : 0);
        const line = passage.lines.slice(0, 6).reduce((best, l) => (cost(l) < cost(best) ? l : best));
        const x = side === 'left' ? start - MARGIN_GAP - INDENT : end + MARGIN_GAP + INDENT;
        const tip = side === 'left'
          ? (line.start - start > FAR ? start : Math.max(line.start, start)) - 8
          : (end - line.edge > FAR ? end : Math.min(line.edge, end)) + 7;
        const out = side === 'left' ? -1 : 1;
        return {
          h, note, side, top: tops[i], height: heights[i], cut: lines[i] > max,
          // The sheet has no width, so its right edge is at 0 too.
          place: side === 'left' ? `right:${-x - (slack[h.id] ?? 0) - PAD}px;max-width:${width.left + PAD}px;transform-origin:100% 13px` : `left:${x}px;max-width:${width.right + PAD}px`,
          tilt: (rand() - 0.6) * 1.6,
          arrow: onPage(h) ? '' : arrow({ x: x - 7 * out, y: y + 2 }, { x: tip, y: line.middle }, (side === 'left' ? start : end) + 6 * out, rand),
        };
      });
    });
  });
  /** Without a margin a star shows where a note on the page stands. */
  const stars = $derived.by(() => {
    if (margin !== null) return [];
    const x = before - view.sheet.getBoundingClientRect().left - 34;
    return found.filter(({ h, passage }) => h.note && onPage(h) && passage.begins).map(({ h, note, passage }) => {
      const rand = random(h.id);
      const [cx, cy] = [x + 15, passage.lines[0].middle];
      const d = [0, 1, 2].map((i) => {
        const turn = (i * Math.PI) / 3 + 0.4 * rand();
        const [dx, dy] = [Math.cos(turn) * 7, Math.sin(turn) * 7];
        return stroke([{ x: cx - dx, y: cy - dy }, { x: cx, y: cy }, { x: cx + dx, y: cy + dy }], rand, 1.9);
      }).join('');
      return { h, note, d, x, y: cy - 15 };
    });
  });
  const lines = $derived(found.filter(({ h }) => !onPage(h)).map(({ h, passage }) => {
    const rand = random(h.id);
    return { h, d: passage.lines.map((l) => underline(l, rand)).join('') };
  }));

  const inWindow = $derived.by(() => {
    void drawn;
    const y = view.sheet.getBoundingClientRect().top;
    return words.map((w) => ({ side: w.side, top: w.top + y, bottom: w.top + w.height + y }));
  });
  $effect(() => {
    written = inWindow.filter((w) => w.side === 'right');
  });
  const hidden = (id: string, i: number) =>
    id === editing || (!!covered && inWindow[i].side === covered.side && inWindow[i].top < covered.bottom + 6 && inWindow[i].bottom > covered.top - 6);

  /** Words selected in a note, with the place for the button under them. */
  let picked = $state.raw<{ h: Highlight; note: Marked; span: Span; x: number; y: number } | null>(null);
  function pick(node: HTMLElement, h: Highlight, note: Marked) {
    // The button may be let go anywhere, also when the drag has left the note.
    window.addEventListener('pointerup', () => setTimeout(() => {
      const selection = document.getSelection();
      if (!selection?.rangeCount || selection.isCollapsed || !node.isConnected) return;
      const all = document.createRange();
      all.selectNodeContents(node);
      const range = selection.getRangeAt(0).cloneRange();
      if (!range.intersectsNode(node)) return;
      if (range.compareBoundaryPoints(Range.START_TO_START, all) < 0) range.setStart(all.startContainer, all.startOffset);
      if (range.compareBoundaryPoints(Range.END_TO_END, all) > 0) range.setEnd(all.endContainer, all.endOffset);
      const span = new TextMap(node).span(range);
      if (!note.text.slice(span.start, span.end).trim()) return;
      const [box, sheet] = [range.getBoundingClientRect(), view.sheet.getBoundingClientRect()];
      const low = box.bottom + 56 > innerHeight;
      picked = { h, note, span, x: Math.max(8, Math.min(box.left, innerWidth - 168)) - sheet.left, y: (low ? box.top - 50 : box.bottom + 6) - sheet.top };
    }), { once: true });
  }
  function drop() {
    picked = null;
    document.getSelection()?.removeAllRanges();
  }
  function mark() {
    const { h, note, span } = picked!;
    drop();
    change(h, format(note.text, toggle(note.text, note.marks, span)));
  }
  /** Comes before the keys of the reader, where H is for the text of the book. */
  function onKey(e: KeyboardEvent) {
    if (!picked || e.metaKey || e.ctrlKey || e.altKey || (e.code !== 'KeyH' && e.key !== 'Escape')) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.code === 'KeyH') mark();
    else drop();
  }
  $effect(() => {
    void words;
    picked = null;
  });

  function onSheet(node: HTMLElement) {
    view.sheet.append(node);
  }
</script>

<svelte:window onkeydowncapture={onKey} onblur={() => picked && drop()} />
<svelte:document onselectionchange={() => { if (document.getSelection()?.isCollapsed) picked = null; }} />

<div class="pencil" style:--grain={grain()} {@attach onSheet}>
  {#each lines as { h, d } (h.id)}<svg aria-hidden="true"><path {d} /></svg>{/each}
  {#each stars as { h, note, d, x, y } (h.id)}
    <svg aria-hidden="true"><path {d} /></svg>
    <button class="star" aria-label="Open the note: {note.text}" title={note.text} style="left:{x}px;top:{y}px" onclick={() => open(h)}></button>
  {/each}
  {#each words as w, i (w.h.id)}
    {const away = $derived(hidden(w.h.id, i))}
    <svg class={[away && 'away']} aria-hidden="true"><path d={w.arrow} /></svg>
    <!-- Safari does not let anyone select the words of a real button. -->
    <div class={['hand words', away && 'away', w.cut && 'cut']} role="button" tabindex="0" aria-label="Change the note: {w.note.text}" title={w.cut ? w.note.text : undefined}
      style="{w.place};top:{w.top}px;max-height:{w.height}px;rotate:{w.tilt}deg"
      onpointerdown={(e) => {
        if (e.button) return;
        view.clearSelection();
        // Else the frame with the book hears where a drag ends.
        e.currentTarget.setPointerCapture(e.pointerId);
        pick(e.currentTarget.querySelector('span')!, w.h, w.note);
      }}
      onclick={() => document.getSelection()?.isCollapsed !== false && open(w.h)}
      onkeydown={(e) => {
        if (e.key !== 'Enter' && e.key !== ' ') return;
        e.preventDefault();
        e.stopPropagation();
        open(w.h);
      }}>
      <span {@attach (node) => { void w.h.note; return measure(node, w.h.id); }}><Words note={w.note} /></span>
    </div>
  {/each}
  {#if picked}
    <div class="card pick" style="left:{picked.x}px;top:{picked.y}px">
      <button class="btn" onpointerdown={(e) => e.preventDefault()} onclick={mark}>{isMarked(picked.note.text, picked.note.marks, picked.span) ? 'Unhighlight' : 'Highlight'}<kbd>H</kbd></button>
    </div>
  {/if}
</div>

<style>
  .pencil { pointer-events: none; }
  svg { position: absolute; top: 0; left: 0; width: 1px; height: 1px; overflow: visible; }
  path { fill: var(--pencil); opacity: 0.85; }
  .words, .star {
    position: absolute; display: block; width: max-content; padding: 0 6px 0 0; border: 0; background: none; overflow: clip; text-align: left; pointer-events: auto; cursor: pointer;
    transform-origin: 0 13px; -webkit-mask: var(--grain) 0 0 / 80px; mask: var(--grain) 0 0 / 80px;
  }
  .words { user-select: text; -webkit-user-select: text; }
  .words :global(.marked) { color: inherit; padding: 0 2px; margin: 0 -2px; border-radius: 6px 3px 7px 4px; }
  .words span { display: block; white-space: pre-wrap; overflow-wrap: anywhere; }
  .words:hover { color: var(--ink); }
  /* The last line that fits fades out at its end. */
  .cut {
    -webkit-mask: linear-gradient(#000, #000) 0 0 / 100% calc(100% - 26px) no-repeat, linear-gradient(90deg, #000 70%, transparent) 0 100% / 100% 26px no-repeat;
    mask: linear-gradient(#000, #000) 0 0 / 100% calc(100% - 26px) no-repeat, linear-gradient(90deg, #000 70%, transparent) 0 100% / 100% 26px no-repeat;
  }
  .star { width: 30px; height: 30px; }
  .pick { position: absolute; z-index: 1; width: max-content; padding: 4px; pointer-events: auto; }
  .pick kbd { margin-left: 8px; font: 500 13px/18px var(--ui-font); color: var(--mute); }
  .away { visibility: hidden; }
</style>
