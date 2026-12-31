<script lang="ts">
  import { assist } from './lib/assist';
  import { api, type Book, type Highlight } from './lib/api';
  import { minutesLeft } from './lib/actions';
  import { toast } from './lib/toast.svelte';
  import { updates } from './lib/updates.svelte';
  import Cover from './Cover.svelte';
  import Icon from './Icon.svelte';

  let { books, open, openHighlight, refresh }: {
    books: Book[];
    open: (id: string) => void;
    openHighlight: (h: Highlight) => void;
    refresh: () => Promise<void>;
  } = $props();

  /** From here on only a page or two of the main text is left. */
  const DONE = 0.985;

  const current = $derived(books.find((b) => b.openedAt && b.progress < DONE) ?? null);
  const shelf = $derived(books.filter((b) => b !== current));
  let place = $state.raw<[string, number] | null>(null);
  let past = $state.raw<Highlight | null>(null);
  let confirming = $state<string | null>(null);

  $effect(() => {
    const book = current;
    void (async () => {
      const left = book ? await api.chapterLeft(book.id) : null;
      const all = (await api.highlights()).filter((h) => h.text);
      if (book !== current) return;
      place = left;
      // A different one each visit, from the current book if it has any.
      const own = all.filter((h) => h.book === book?.id);
      const pool = own.length ? own : all;
      past = pool[Math.floor(Math.random() * pool.length)] ?? null;
    })().catch(console.error);
  });

  const status = (b: Book) =>
    !b.openedAt ? 'Not started' : b.progress >= DONE ? 'Finished' : b.progress < 0.005 ? 'Just started' : `${Math.round(b.progress * 100)}% read`;

  async function remove(book: Book) {
    confirming = null;
    try {
      await api.removeBook(book.id);
      // Claude Code's copy of the conversation goes too. It must not stop the removal.
      void assist.forget(book.id).catch(console.error);
      toast.show(`Removed ${book.title}. Its highlights and words return if you add it again.`);
    } catch (e) {
      toast.show(String(e));
    }
    await refresh();
  }
</script>

<main>
  {#if !books.length}
    <p class="empty">Drop an EPUB or PDF here to start reading.</p>
  {/if}

  {#if current}
    <section class="current">
      <button class="plain" onclick={() => open(current.id)} aria-label={`Continue ${current.title}`}>
        <Cover book={current} width={220} height={320} />
      </button>
      <div class="about">
        <h1>{current.title}</h1>
        <p class="mute">
          {#if place}{place[0]}<br />{minutesLeft(place[1])}{:else}{current.author}{/if}
        </p>
        <button class="btn primary big" onclick={() => open(current.id)}>Continue reading</button>
      </div>
      {#if past}
        {const h = $derived(past)}
        <div class="past">
          <span class="mute">You marked this in {h.book === current.id ? (h.chapter ?? h.bookTitle) : h.bookTitle}</span>
          <button class="plain" onclick={() => openHighlight(h)} title="Open in book"><span class="marked">{h.text}</span></button>
        </div>
      {/if}
    </section>
  {/if}

  {#if shelf.length}
    <section>
      <h2>{current ? 'Your books' : 'Your library'}</h2>
      <ul>
        {#each shelf as book (book.id)}
          <li>
            <button class="plain" onclick={() => open(book.id)}>
              <Cover {book} width={160} height={232} />
              <span class="title">{book.title}</span>
            </button>
            <div class="foot mute">
              {#if confirming === book.id}
                <button class="btn outline" onclick={() => remove(book)}>Remove</button>
                <button class="btn" onclick={() => (confirming = null)}>Keep</button>
              {:else}
                {status(book)}
                <button class="btn icon" aria-label={`Remove ${book.title}`} onclick={() => (confirming = book.id)}>
                  <Icon name="close" size={14} />
                </button>
              {/if}
            </div>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  {#if updates.current}
    <footer class="mute">
      <span>cho {updates.current}</span>
      {#if updates.problem && !updates.next}<span role="status">{updates.problem}</span>{/if}
      {#if updates.step === 'checking'}<span role="status">Looking for a new version</span>
      {:else if updates.step === 'newest'}<span role="status">This is the newest version.</span>
      {:else if !updates.next}<button class="btn" onclick={() => void updates.check()}>Check for updates</button>{/if}
    </footer>
  {/if}
</main>

<style>
  main { flex: 1; overflow: auto; padding: 36px clamp(28px, 7vw, 96px) 60px; display: flex; flex-direction: column; gap: 52px; }
  .empty { margin: auto; font: 500 20px/28px var(--ui-font); color: var(--mute); }
  footer { margin-top: auto; display: flex; flex-wrap: wrap; align-items: center; gap: 4px 12px; min-height: 36px; font-size: 14px; }
  .plain { border: 0; padding: 0; background: none; text-align: left; border-radius: 3px; }
  .current { display: flex; flex-wrap: wrap; gap: 32px 48px; align-items: flex-end; }
  .about { flex: 1 1 300px; display: flex; flex-direction: column; align-items: flex-start; gap: 20px; }
  h1 { font: 500 44px/50px var(--book-font); letter-spacing: -0.015em; max-width: 560px; }
  .about p { font-size: 16px; line-height: 24px; }
  .big { min-height: 44px; padding: 0 20px; font-size: 16px; }
  .past { width: 320px; display: flex; flex-direction: column; gap: 12px; }
  .past > .mute { font: 500 14px/20px var(--ui-font); }
  .past button { font: 400 18px/29px var(--book-font); display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 7; line-clamp: 7; overflow: hidden; }
  h2 { font: 600 18px/24px var(--ui-font); margin-bottom: 20px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 36px; }
  li { width: 160px; }
  .title { display: block; margin-top: 12px; font: 500 14px/20px var(--ui-font); }
  .foot { display: flex; align-items: center; justify-content: space-between; font-size: 14px; min-height: 36px; }
  .foot .icon { opacity: 0; width: 28px; min-height: 28px; }
  li:hover .icon, .icon:focus-visible { opacity: 1; }
</style>
