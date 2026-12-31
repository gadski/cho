<script lang="ts">
  // A note of the reader, with the words they highlighted in it.
  import { pieces, type Marked } from './lib/marks';

  let { note }: { note: Marked } = $props();
</script>

{#each pieces(note) as p, i (i)}{#if p.on}<mark class="marked">{p.text}</mark>{:else}{p.text}{/if}{/each}
