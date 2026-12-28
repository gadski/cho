<script lang="ts">
  import { onDestroy } from 'svelte';
  import { hush, saveText, speak } from './lib/api';
  import { assist, explainProblem, type Word } from './lib/assist';
  import { toast } from './lib/toast.svelte';
  import Icon from './Icon.svelte';

  onDestroy(hush);
  let { only, open }: { only: string | null; open: (w: Word) => void } = $props();

  let query = $state('');
  // svelte-ignore state_referenced_locally
  let book = $state<string | null>(only);
  let all = $state.raw<Word[]>([]);
  let loaded = $state(false);

  const books = $derived(Map.groupBy(all, (w) => w.book));
  const shown = $derived(book ? all.filter((w) => w.book === book) : all);
  const failed = (e: unknown) => toast.show(explainProblem(e));

  async function refresh(q = query) {
    const found = await assist.words(q);
    if (q !== query) return;
    all = found;
    // Coming from a book without words, show the ones there are.
    if (!loaded && !found.some((w) => w.book === book)) book = null;
    loaded = true;
  }
  $effect(() => {
    void refresh(query).catch(failed);
  });

  async function remove(w: Word) {
    await assist.removeWord(w.id);
    await refresh();
    toast.show(`Removed “${w.word}”`, () => void assist.restoreWord(w.id).then(() => refresh()).catch(failed));
  }

  async function save(format: 'csv' | 'anki') {
    const name = (book && books.get(book)?.[0].bookTitle) || 'cho';
    const file = `${name.replace(/[/:\\]/g, '-')} vocabulary${format === 'csv' ? '.csv' : ' for Anki.txt'}`;
    if (await saveText(file, await assist.exportWords(book, format))) {
      toast.show(format === 'csv' ? 'Saved' : 'Saved. In Anki, choose File, then Import.');
    }
  }
</script>

<main>
  <aside>
    <button class={['btn', !book && 'on']} onclick={() => (book = null)}><span>All books</span><span class="mute">{all.length}</span></button>
    {#each books as [id, list] (id)}
      <button class={['btn', book === id && 'on']} onclick={() => (book = id)}>
        <span>{list[0].bookTitle}</span><span class="mute">{list.length}</span>
      </button>
    {/each}
    <button class="btn save first" disabled={!shown.length} onclick={() => save('anki').catch(failed)}><Icon name="save" />Export for Anki</button>
    <button class="btn save" disabled={!shown.length} onclick={() => save('csv').catch(failed)}><Icon name="save" />Export as a table (CSV)</button>
  </aside>
  <div class="list">
    <label class="field">
      <Icon name="search" />
      <input type="text" aria-label="Search your vocabulary" placeholder="Search your vocabulary" bind:value={query} />
    </label>
    <div class="scroll">
      {#each shown as w (w.id)}
        <article>
          <h2><span>{w.word}<button class="btn icon" aria-label={`Say ${w.word}`} title="Say it" onclick={() => void speak(w.word, w.bookLanguage).catch(failed)}><Icon name="speak" /></button></span><span class="translation">{w.translation}</span></h2>
          {#if w.before || w.after}<p class="sentence">{w.before}<b>{w.word}</b>{w.after}</p>{/if}
          {#if w.note}<p class="note">{w.note}</p>{/if}
          <div class="foot mute">
            <span>{w.bookTitle}{w.chapter ? `, ${w.chapter}` : ''}</span>
            <button class="btn" aria-label={`Remove ${w.word}`} onclick={() => remove(w).catch(failed)}>Remove</button>
            <button class="btn" onclick={() => open(w)}>Open in book</button>
          </div>
        </article>
      {:else}
        {#if loaded}
          <p class="mute">
            {query ? 'No word matches. Try fewer letters, or choose All books.' : 'Double-click a word while you read, then press T. Its translation is saved here with the sentence.'}
          </p>
        {/if}
      {/each}
    </div>
  </div>
</main>

<style>
  main { flex: 1; min-height: 0; padding: 28px clamp(28px, 7vw, 96px) 0; display: flex; gap: clamp(24px, 5vw, 64px); }
  aside { width: 220px; flex: none; display: flex; flex-direction: column; gap: 4px; padding-top: 72px; overflow: auto; }
  aside .btn { justify-content: space-between; text-align: left; white-space: normal; padding-block: 8px; flex: none; }
  aside .mute { font-weight: 400; }
  aside .save { justify-content: flex-start; }
  aside .first { margin-top: 20px; }
  .list { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 28px; }
  .scroll { overflow: auto; padding: 0 24px 40px 0; display: flex; flex-direction: column; gap: 28px; }
  article { max-width: 740px; display: flex; flex-direction: column; gap: 8px; overflow-wrap: anywhere; }
  h2, p { user-select: text; -webkit-user-select: text; }
  h2 { font: 500 22px/30px var(--book-font); display: flex; flex-wrap: wrap; column-gap: 18px; }
  h2 .btn { width: 30px; min-height: 30px; margin-left: 4px; vertical-align: 2px; color: var(--mute); }
  .translation { color: var(--blue); }
  .sentence { font: 400 17px/27px var(--book-font); }
  .sentence b { font-weight: inherit; background: color-mix(in srgb, var(--blue) 15%, transparent); border-radius: 3px; padding: 1px 0; }
  .foot { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; font-size: 14px; line-height: 20px; }
  .foot span { flex: 1 1 180px; }
</style>
