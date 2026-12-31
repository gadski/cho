<script lang="ts">
  import { api, BARE, onPage, saveText, type Highlight } from './lib/api';
  import { deleteWithUndo } from './lib/actions';
  import { parse } from './lib/marks';
  import { toast } from './lib/toast.svelte';
  import Icon from './Icon.svelte';
  import Note from './Note.svelte';
  import Words from './Words.svelte';

  let { only, open }: { only: string | null; open: (h: Highlight) => void } = $props();

  let query = $state('');
  // svelte-ignore state_referenced_locally
  let book = $state<string | null>(only);
  let all = $state.raw<Highlight[]>([]);
  let loaded = $state(false);
  let editing = $state<string | null>(null);

  const books = $derived(Map.groupBy(all, (h) => h.book));
  const shown = $derived(book ? all.filter((h) => h.book === book) : all);

  async function refresh(q = query) {
    const found = await api.highlights(q);
    if (q !== query) return;
    all = found;
    // Coming from a book without highlights, show the ones there are.
    if (!loaded && !found.some((h) => h.book === book)) book = null;
    loaded = true;
  }
  $effect(() => {
    void refresh(query).catch((e) => toast.show(String(e)));
  });

  async function save() {
    const name = book ? books.get(book)?.[0].bookTitle : null;
    try {
      const file = `${(name ?? 'Highlights').replace(/[/:\\]/g, '-')}.md`;
      if (await saveText(file, await api.highlightsMarkdown(book))) toast.show('Saved');
    } catch (e) {
      toast.show(String(e));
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
    <button class="btn save" disabled={!shown.length} onclick={save}><Icon name="save" />Export as Markdown</button>
  </aside>
  <div class="list">
    <label class="field">
      <Icon name="search" />
      <input type="text" aria-label="Search highlights" placeholder="Search your highlights and notes" bind:value={query} />
    </label>
    <div class="scroll">
      {#each shown as h (h.id)}
        <article>
          {#if !onPage(h)}<p class="text"><span class={h.color === BARE ? 'commented' : 'marked'}>{h.text}</span></p>{/if}
          {#if editing === h.id}
            <Note highlight={h} focus done={async () => { editing = null; await refresh(); }} />
          {:else if h.note}
            <p class="own"><Words note={parse(h.note)} /></p>
          {/if}
          <div class="foot mute">
            <span>{onPage(h) ? 'On the page, ' : ''}{h.bookTitle}{h.chapter ? `, ${h.chapter}` : ''}</span>
            <button class="btn" onclick={() => (editing = h.id)}>{h.note ? 'Edit note' : 'Add note'}</button>
            <button class="btn" onclick={() => deleteWithUndo(h, () => refresh())}>Delete</button>
            <button class="btn" onclick={() => open(h)}>Open in book</button>
          </div>
        </article>
      {:else}
        {#if loaded}
          <p class="mute">
            {query ? 'No highlight has these words. Try fewer words, or choose All books.' : 'Click a sentence while you read, then press H to save it here.'}
          </p>
        {/if}
      {/each}
    </div>
  </div>
</main>

<style>
  main { flex: 1; min-height: 0; padding: 28px clamp(28px, 7vw, 96px) 0; display: flex; gap: clamp(24px, 5vw, 64px); }
  aside { width: 220px; flex: none; display: flex; flex-direction: column; gap: 4px; padding-top: 72px; overflow: auto; }
  aside .btn { justify-content: space-between; text-align: left; white-space: normal; padding-block: 8px; }
  aside .mute { font-weight: 400; }
  aside .save { margin-top: 20px; justify-content: flex-start; }
  .list { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 28px; }
  .scroll { overflow: auto; padding: 0 24px 40px 0; display: flex; flex-direction: column; gap: 32px; }
  article { max-width: 740px; display: flex; flex-direction: column; gap: 10px; }
  .text { font: 400 19px/31px var(--book-font); user-select: text; -webkit-user-select: text; }
  .own { white-space: pre-wrap; user-select: text; -webkit-user-select: text; }
  .foot { display: flex; align-items: center; gap: 4px; font-size: 14px; line-height: 20px; }
  .foot span { flex: 1; }
</style>
