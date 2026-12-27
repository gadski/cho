<script lang="ts">
  import { parseProse, type Run } from './lib/prose';

  let { text }: { text: string } = $props();
  const blocks = $derived(parseProse(text));
</script>

{#snippet line(runs: Run[])}{#each runs as r, i (i)}{#if r.style === 'bold'}<b>{r.text}</b>{:else if r.style === 'italic'}<i>{r.text}</i>{:else if r.style === 'code'}<code>{r.text}</code>{:else}{r.text}{/if}{/each}{/snippet}

<div class="prose">
  {#each blocks as b, i (i)}
    {#if b.kind === 'text'}<p>{@render line(b.runs)}</p>
    {:else if b.kind === 'code'}<pre>{b.text}</pre>
    {:else}
      <svelte:element this={b.ordered ? 'ol' : 'ul'}>
        {#each b.items as item, j (j)}<li>{@render line(item)}</li>{/each}
      </svelte:element>
    {/if}
  {/each}
</div>

<style>
  .prose { display: flex; flex-direction: column; gap: 10px; overflow-wrap: anywhere; user-select: text; -webkit-user-select: text; cursor: auto; }
  p { white-space: pre-line; }
  ol, ul { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 4px; }
  b { font-weight: 600; }
  code, pre { font: 400 13px/20px ui-monospace, monospace; }
  pre { margin: 0; white-space: pre-wrap; }
</style>
