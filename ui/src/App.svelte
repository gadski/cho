<script lang="ts">
  import { onMount } from 'svelte';
  import { api, onIncomingBooks, onPage, pickBooks, type Book, type Pos } from './lib/api';
  import type { Span } from './lib/anchors';
  import type { Spot } from './lib/view';
  import { applyTheme } from './lib/design';
  import { DEFAULT_STYLE, type Shown, type Style } from './lib/view';
  import { toast } from './lib/toast.svelte';
  import { updates } from './lib/updates.svelte';
  import Icon from './Icon.svelte';
  import Library from './Library.svelte';
  import Memory from './Memory.svelte';
  import Highlights from './Highlights.svelte';
  import Reader from './Reader.svelte';
  import Vocabulary from './Vocabulary.svelte';

  type Screen =
    | { name: 'library' }
    /** `reading` is the book to go back to, when the list was opened from its page. */
    | { name: 'highlights' | 'vocabulary' | 'memory'; reading?: Book }
    | { name: 'reader'; book: string; at?: { pos: Pos; mark?: Span } };

  let screen = $state.raw<Screen>({ name: 'library' });
  /** Stays the same while the reader looks from one list to the other. */
  const reading = $derived('reading' in screen ? screen.reading : undefined);
  let books = $state.raw<Book[]>([]);
  let style = $state.raw<Style>(DEFAULT_STYLE);
  let ready = $state(false);
  let dropping = $state(false);

  const night = matchMedia('(prefers-color-scheme: dark)');
  let systemDark = $state(night.matches);
  night.addEventListener('change', (e) => (systemDark = e.matches));
  const shown = $derived<Shown>({
    ...style,
    theme: style.theme === 'system' ? (systemDark ? 'dark' : 'light') : style.theme,
  });
  $effect.pre(() => applyTheme(shown.theme));

  async function refresh() {
    books = await api.books();
  }

  async function show(next: Screen) {
    if (next.name === 'library') await refresh().catch((e) => toast.show(String(e)));
    screen = next;
  }

  let queue: string[] = [];
  let adding = false;
  /** Finder can hand over several books one by one, so all that arrive meanwhile are one batch. */
  async function add(paths: string[]) {
    dropping = false;
    queue.push(...paths);
    if (adding || !queue.length) return;
    adding = true;
    const added: Book[] = [];
    try {
      for (let path = queue.shift(); path; path = queue.shift()) {
        try {
          const book = await api.importBook(path);
          if (!book.indexed) {
            // A PDF gets its title, cover and searchable text now, not when it is first opened.
            const { ensureIndexed } = await import('./lib/pdf-view');
            await ensureIndexed(book, (done) => toast.show(`Reading ${book.title}… ${Math.round(done * 100)}%`));
          }
          added.push(book);
        } catch (e) {
          toast.show(`${path.split('/').pop()}: ${e}`);
        }
      }
    } finally {
      adding = false;
    }
    if (added.length === 1) await show({ name: 'reader', book: added[0].id });
    else if (added.length) await show({ name: 'library' });
  }

  /** Shows a highlight or a word where it is in its book. */
  function openPlace(h: Spot & { book: string; color?: string }) {
    void show({
      name: 'reader',
      book: h.book,
      at: { pos: { section: h.section, offset: h.start }, mark: h.color && onPage({ color: h.color }) ? undefined : { start: h.start, end: h.end } },
    });
  }

  function setStyle(change: Partial<Style>) {
    style = { ...style, ...change };
    void api.setSetting('style', style).catch(console.error);
  }

  onMount(async () => {
    try {
      style = { ...DEFAULT_STYLE, ...(await api.setting<Partial<Style>>('style')) };
      await refresh();
    } catch (e) {
      toast.show(String(e));
    }
    ready = true;
    void updates.start().catch(console.error);
    await onIncomingBooks((paths) => void add(paths), (over) => (dropping = over));
  });
</script>

{#if !ready}
  <div class="bar" data-tauri-drag-region></div>
{:else if screen.name === 'reader'}
  {#key screen}
    <Reader id={screen.book} at={screen.at} style={shown} chosen={style} {setStyle}
      library={() => show({ name: 'library' })}
      allHighlights={(reading) => show({ name: 'highlights', reading })}
      vocabulary={(reading) => show({ name: 'vocabulary', reading })}
      memories={(reading) => show({ name: 'memory', reading })} />
  {/key}
{:else}
  <div class="screen">
    <div class="bar" data-tauri-drag-region>
      {#if screen.name !== 'library' && screen.reading}
        {const id = $derived(screen.reading.id)}
        <button class="btn" onclick={() => show({ name: 'reader', book: id })}><Icon name="left" />Back to the page</button>
      {/if}
      <button class={['btn', screen.name === 'library' && 'on']} onclick={() => show({ name: 'library' })}>Library</button>
      <button class={['btn', screen.name === 'highlights' && 'on']} onclick={() => show({ name: 'highlights', reading })}>Highlights</button>
      <button class={['btn', screen.name === 'vocabulary' && 'on']} onclick={() => show({ name: 'vocabulary', reading })}>Vocabulary</button>
      <button class={['btn', screen.name === 'memory' && 'on']} onclick={() => show({ name: 'memory', reading })}>Memory</button>
      <span class="space" data-tauri-drag-region></span>
      {#if updates.next}
        {#if updates.step === 'loading'}
          <span class="update mute">Downloading {Math.round(updates.share * 100)}%</span>
        {:else if updates.step === 'ready' || updates.step === 'installing'}
          <button class="btn update" disabled={updates.step === 'installing'} onclick={() => void updates.install()}>
            {updates.step === 'installing' ? 'Updating' : 'Restart to update'}
          </button>
        {:else}
          <button class="btn update" onclick={() => void updates.download()}>Update to {updates.next}</button>
        {/if}
      {/if}
      <button class="btn outline" onclick={async () => add(await pickBooks())}><Icon name="plus" />Add a book</button>
    </div>
    {#if updates.next && updates.problem}<p class="problem mute" role="status">{updates.problem}</p>{/if}
    {#if screen.name === 'library'}
      <Library {books} {refresh} open={(book) => show({ name: 'reader', book })} openHighlight={openPlace} />
    {:else if screen.name === 'highlights'}
      <Highlights only={screen.reading?.id ?? null} open={openPlace} />
    {:else if screen.name === 'memory'}
      <Memory />
    {:else}
      <Vocabulary only={screen.reading?.id ?? null} open={openPlace} />
    {/if}
  </div>
{/if}

{#if dropping}<div class="drop">Drop to add it to your library</div>{/if}
{#if toast.message}
  <div class="toast" role="status">
    {toast.message}
    {#if toast.undo}<button onclick={() => toast.runUndo()}>Undo</button>{/if}
  </div>
{/if}

<style>
  .screen { height: 100%; display: flex; flex-direction: column; }
  .update { font: 500 14px/20px var(--ui-font); margin-right: 8px; }
  .problem { padding: 0 20px 8px; font-size: 14px; line-height: 20px; text-align: right; }
  .btn.update { color: var(--blue); }
  .drop {
    position: fixed; inset: 12px; display: grid; place-items: center; font: 500 20px/28px var(--ui-font); z-index: 30;
    border: 2px dashed var(--blue); border-radius: 12px; background: var(--desk); opacity: 0.94; pointer-events: none;
  }
  .toast {
    position: fixed; bottom: 72px; left: 50%; transform: translateX(-50%); z-index: 40; max-width: 80vw;
    background: var(--ink); color: var(--page); padding: 9px 16px; border-radius: 8px;
  }
  .toast button { border: 0; background: none; text-decoration: underline; padding: 0 0 0 10px; }
</style>
