<script lang="ts">
  import { onDestroy } from 'svelte';
  import { api, BARE, onPage, type Highlight } from './lib/api';
  import { takeFocus } from './lib/focus';
  import { covered, edited, format, parse, toggle } from './lib/marks';
  import { toast } from './lib/toast.svelte';
  import Words from './Words.svelte';

  let { highlight, focus = false, done, opinion }: {
    highlight: Highlight; focus?: boolean; done: () => unknown;
    /** Asks cho what it thinks of the note. */
    opinion?: (note: string) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  const { id, note } = highlight;
  const first = parse(note);
  let text = $state(first.text);
  let marks = $state.raw(first.marks);
  let field = $state<HTMLTextAreaElement>();
  let shade = $state<HTMLElement>();
  let chosen = $state.raw({ start: 0, end: 0 });
  /** What the button highlights: the selected words, or without any the whole note. */
  const target = $derived(chosen.start < chosen.end ? chosen : { start: 0, end: text.length });
  /** What is stored. The note can be left and picked up again many times, as when the reader changes apps. */
  let stored = note;
  let gone = false;
  let bare = false;
  $effect.pre(() => {
    if (highlight) bare = highlight.color === BARE || !!onPage(highlight);
  });

  async function save() {
    const next = format(text, marks);
    if (next === stored) return;
    const before = stored;
    stored = next;
    try {
      await api.updateHighlight(id, { note: next });
    } catch (e) {
      stored = before;
      toast.show(String(e));
    }
  }

  function choose() {
    if (field) chosen = { start: field.selectionStart, end: field.selectionEnd };
  }
  function mark() {
    choose();
    marks = toggle(text, marks, target);
  }

  async function leave() {
    if (gone) return;
    await save();
    await done();
  }

  // A turned page or a click on it takes the field away, and WebKit then reports no blur.
  onDestroy(() => {
    gone = true;
    // A comment without words is nothing, so it goes.
    if (bare && !text.trim()) void api.deleteHighlight(id).then(done).catch(console.error);
    else if (format(text, marks) !== stored) void save().then(done).catch(console.error);
  });
</script>

<svelte:document onselectionchange={choose} />

<!-- A text field cannot colour words, so the same text lies behind it with only its marks showing. It also gives the field its height. -->
<div class="field-note">
  <div class="shade" aria-hidden="true" bind:this={shade}><Words note={{ text, marks }} />{'\u200b'}</div>
  <textarea class="note" rows="1" aria-label="Note" placeholder={highlight?.color === BARE ? 'Write a comment' : highlight && onPage(highlight) ? 'Write on the page' : 'Add a note'} {@attach focus && takeFocus}
    bind:this={field}
    bind:value={() => text, (next) => {
      marks = edited(text, next, field?.selectionEnd ?? next.length, marks);
      text = next;
    }}
    onscroll={() => shade && field && (shade.scrollTop = field.scrollTop)}
    onblur={leave}
    onkeydown={(e) => {
      e.stopPropagation();
      if (e.key === 'Escape' || (e.key === 'Enter' && !e.shiftKey)) {
        e.preventDefault();
        e.currentTarget.blur();
      } else if (e.code === 'KeyH' && e.shiftKey && (e.metaKey || e.ctrlKey)) {
        e.preventDefault();
        mark();
      }
    }}></textarea>
</div>
{#if text.trim()}
  <div class="tools">
    {#if opinion}<button class="btn outline" onclick={() => opinion(text.trim())}>What does cho think?</button>{/if}
    <!-- The field keeps its focus and its selection. -->
    <button class="btn outline" title="⇧⌘H" onmousedown={(e) => e.preventDefault()} onclick={mark}>
      {covered(text, marks, target) ? 'Unhighlight' : 'Highlight'} {chosen.start < chosen.end ? 'words' : 'note'}
    </button>
  </div>
{/if}

<style>
  .field-note { display: grid; flex: none; max-height: 200px; position: relative; }
  .field-note > * { grid-area: 1 / 1; min-width: 0; }
  .field-note textarea { height: 100%; field-sizing: fixed; position: relative; overflow-wrap: break-word; }
  .shade { max-height: 200px; min-height: 42px; padding: 9px 10px; overflow: hidden; white-space: pre-wrap; overflow-wrap: break-word; color: transparent; user-select: none; -webkit-user-select: none; }
  .shade :global(.marked) { color: transparent; padding: 1px 0; border-radius: 2px; }
  .field-note textarea { color: var(--ink); }
  .tools { display: flex; flex-wrap: wrap; gap: 8px; flex: none; }
  /* Both buttons fit side by side in the window of a note. */
  .tools .btn { padding: 0 10px; }
</style>
