<script lang="ts">
  import type { Meaning } from './lib/assist';
  import { shorten } from './lib/meaning';
  import Icon from './Icon.svelte';

  let { meaning, few, say }: { meaning: Meaning; /** Senses shown at first. */ few: number; say: (text: string) => void } = $props();

  let all = $state(false);
  const short = $derived(shorten(meaning.entries, few));
  const entries = $derived(all ? meaning.entries : short.entries);
</script>

<section aria-label="Dictionary">
  <h2>{meaning.word}<button class="btn icon" aria-label={`Say ${meaning.word}`} title="Say it" onclick={() => say(meaning.word)}><Icon name="speak" /></button></h2>
  {#each entries as e, i (i)}
    <div>
      {#if e.pronunciation || e.headword !== meaning.word}
        <p class="mute">{#if e.headword !== meaning.word}<b>{e.headword}</b>{/if}{#if e.pronunciation}<span>{e.pronunciation}</span>{/if}</p>
      {/if}
      {#each e.groups as g, j (j)}
        {#if g.part}<p class="part">{g.part}</p>{/if}
        {#if g.senses.length > 1}<ol>{#each g.senses as s, k (k)}<li>{s}</li>{/each}</ol>{:else}<p class="sense">{g.senses[0]}</p>{/if}
      {/each}
    </div>
  {/each}
  <footer class="mute">
    <span>{meaning.source ?? 'Not in the dictionaries of this Mac'}</span>
    {#if short.more}<button class="btn" aria-label={all ? 'Less of the dictionary' : 'More meanings'} aria-expanded={all} onclick={() => (all = !all)}>{all ? 'Less' : 'More'}</button>{/if}
  </footer>
</section>

<style>
  section { display: flex; flex-direction: column; gap: 8px; padding-bottom: 12px; border-bottom: 1px solid var(--line); user-select: text; -webkit-user-select: text; overflow-wrap: anywhere; }
  h2 { font: 500 22px/30px var(--book-font); display: flex; align-items: center; gap: 4px; }
  h2 .btn { width: 30px; min-height: 30px; color: var(--blue); }
  div { display: flex; flex-direction: column; gap: 3px; }
  div > .mute { display: flex; flex-wrap: wrap; gap: 0 10px; }
  div b { font: 500 16px/23px var(--book-font); color: var(--ink); }
  .part { font: italic 400 14px/21px var(--book-font); color: var(--mute); }
  .part:not(:first-child) { margin-top: 3px; }
  .sense, ol { font: 400 16px/24px var(--book-font); }
  ol { margin: 0; padding-left: 20px; }
  li::marker { font: 400 13px/24px var(--ui-font); color: var(--mute); }
  footer { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0 8px; font-size: 13px; line-height: 18px; }
  footer .btn { min-height: 28px; padding: 0 8px; margin-right: -8px; font-size: 13px; font-weight: 400; color: var(--blue); }
</style>
