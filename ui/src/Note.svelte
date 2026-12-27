<script lang="ts">
  import { api, type Highlight } from './lib/api';
  import { toast } from './lib/toast.svelte';

  let { highlight, focus = false, done }: { highlight: Highlight; focus?: boolean; done: () => unknown } = $props();

  let saved = false;
  async function save(text: string) {
    if (saved) return;
    saved = true;
    try {
      if (text.trim() !== highlight.note) await api.updateHighlight(highlight.id, { note: text.trim() });
    } catch (e) {
      toast.show(String(e));
    }
    await done();
  }
</script>

<!-- svelte-ignore a11y_autofocus -->
<textarea class="note" rows="1" aria-label="Note" placeholder="Add a note" autofocus={focus} value={highlight.note}
  onblur={(e) => save(e.currentTarget.value)}
  onkeydown={(e) => {
    e.stopPropagation();
    if (e.key === 'Escape' || (e.key === 'Enter' && !e.shiftKey)) {
      e.preventDefault();
      e.currentTarget.blur();
    }
  }}></textarea>
