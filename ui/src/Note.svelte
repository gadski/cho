<script lang="ts">
  import { onDestroy } from 'svelte';
  import { api, BARE, onPage, type Highlight } from './lib/api';
  import { takeFocus } from './lib/focus';
  import { toast } from './lib/toast.svelte';

  let { highlight, focus = false, done, opinion }: {
    highlight: Highlight; focus?: boolean; done: () => unknown;
    /** Asks cho what it thinks of the note. */
    opinion?: (note: string) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  const { id, note } = highlight;
  let text = $state(note);
  /** What is stored. The note can be left and picked up again many times, as when the reader changes apps. */
  let stored = note;
  let gone = false;
  let bare = false;
  $effect.pre(() => {
    if (highlight) bare = highlight.color === BARE || !!onPage(highlight);
  });

  async function save() {
    const next = text.trim();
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
    else if (text.trim() !== stored) void save().then(done).catch(console.error);
  });
</script>

<textarea class="note" rows="1" aria-label="Note" placeholder={highlight?.color === BARE ? 'Write a comment' : highlight && onPage(highlight) ? 'Write on the page' : 'Add a note'} {@attach focus && takeFocus} bind:value={text}
  onblur={leave}
  onkeydown={(e) => {
    e.stopPropagation();
    if (e.key === 'Escape' || (e.key === 'Enter' && !e.shiftKey)) {
      e.preventDefault();
      e.currentTarget.blur();
    }
  }}></textarea>
{#if opinion && text.trim()}
  <button class="btn outline opinion" onclick={() => opinion(text.trim())}>What does cho think?</button>
{/if}

<style>
  .opinion { align-self: flex-start; flex: none; }
</style>
