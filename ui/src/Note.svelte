<script lang="ts">
  import { onDestroy } from 'svelte';
  import { api, type Highlight } from './lib/api';
  import { takeFocus } from './lib/focus';
  import { toast } from './lib/toast.svelte';

  let { highlight, focus = false, done }: { highlight: Highlight; focus?: boolean; done: () => unknown } = $props();

  // svelte-ignore state_referenced_locally
  const { id, note } = highlight;
  let text = $state(note);
  /** What is stored. The note can be left and picked up again many times, as when the reader changes apps. */
  let stored = note;
  let gone = false;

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
    if (text.trim() !== stored) void save().then(done).catch(console.error);
  });
</script>

<textarea class="note" rows="1" aria-label="Note" placeholder="Add a note" {@attach focus && takeFocus} bind:value={text}
  onblur={leave}
  onkeydown={(e) => {
    e.stopPropagation();
    if (e.key === 'Escape' || (e.key === 'Enter' && !e.shiftKey)) {
      e.preventDefault();
      e.currentTarget.blur();
    }
  }}></textarea>
