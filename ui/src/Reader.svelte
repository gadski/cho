<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { api, openUrl, type Book, type Highlight, type Hit, type OpenBook, type Pos } from './lib/api';
  import type { Span } from './lib/anchors';
  import { MARGIN_GAP, THEMES, type Size, type Theme } from './lib/design';
  import type { BookView, Box, Place, Selected, Shown, Style } from './lib/view';
  import { deleteWithUndo, minutesLeft } from './lib/actions';
  import { toast } from './lib/toast.svelte';
  import { EpubView } from './lib/epub-view';
  import Icon from './Icon.svelte';
  import Note from './Note.svelte';

  let { id, at, style, chosen, setStyle, library, allHighlights }: {
    id: string;
    at?: { pos: Pos; mark: Span };
    /** What is on screen; `chosen` still says "system" when the theme follows macOS. */
    style: Shown;
    chosen: Style;
    setStyle: (change: Partial<Style>) => void;
    library: () => void;
    allHighlights: (reading: Book) => void;
  } = $props();

  let host: HTMLElement;
  let view = $state.raw<BookView | null>(null);
  let open = $state.raw<OpenBook | null>(null);
  let highlights = $state.raw<Highlight[]>([]);
  let place = $state.raw<Place | null>(null);
  let selected = $state.raw<Selected | null>(null);
  let active = $state.raw<{ id: string; box: Box } | null>(null);
  let panel = $state<'contents' | 'search' | 'style' | null>(null);
  let status = $state('Opening…');
  let back = $state.raw<Pos[]>([]);
  let query = $state('');
  let hits = $state.raw<Hit[] | null>(null);
  let searchBox = $state<HTMLInputElement>();
  let height = $state(0);

  const pdf = $derived(open?.book.format === 'pdf');
  const marked = $derived(highlights.find((h) => h.id === active?.id));
  const chapter = $derived.by(() => {
    if (!open || !place) return null;
    // A page belongs to the last chapter that starts on or before it.
    const { section, start, end } = place;
    const last = Math.max(start, end - 1);
    return open.chapters.findLast((c) => c.start.section < section || (c.start.section === section && c.start.offset <= last)) ?? null;
  });
  function chars(from: Pos, to: Pos, mainOnly = false): number {
    let sum = 0;
    for (let i = from.section; i <= to.section && i < open!.sections.length; i++) {
      const s = open!.sections[i];
      if (mainOnly && !s.main) continue;
      sum += (i === to.section ? to.offset : s.len) - (i === from.section ? from.offset : 0);
    }
    return sum;
  }
  const progress = $derived.by(() => {
    if (!open || !place) return null;
    const first = { section: 0, offset: 0 };
    const here = { section: place.section, offset: place.end };
    const last = { section: open.sections.length, offset: 0 };
    return {
      share: chars(first, here, true) / (chars(first, last, true) || 1),
      left: chapter ? minutesLeft(chars(here, chapter.end)) : '',
    };
  });

  // ---- What has been read ---------------------------------------------------------------

  let shownSince = 0;
  let shownFor = 0;
  function flushReading() {
    const now = performance.now();
    if (place && !document.hidden) {
      shownFor += now - shownSince;
      if (place.end > place.start) {
        void api.recordReading(id, place.section, place.start, place.end, shownFor).catch(console.error);
      }
    }
    shownSince = now;
  }

  function onPlace(next: Place, moved: boolean) {
    flushReading();
    shownFor = 0;
    place = next;
    active = null;
    if (moved) void api.setPosition(id, { section: next.section, offset: next.start }).catch(console.error);
  }

  async function markRead() {
    if (!place) return;
    await api.markRead(id, { section: place.section, offset: place.end });
    panel = null;
    toast.show('Marked as read up to this page');
  }

  // ---- Moving around --------------------------------------------------------------------

  const failed = (e: unknown) => toast.show(String(e));

  function jump(pos: Pos, mark?: Span) {
    if (place) back = [...back.slice(-19), { section: place.section, offset: place.start }];
    selected = active = null;
    panel = null;
    void view?.goTo(pos, mark).catch(failed);
  }

  function goBack() {
    const pos = back.at(-1);
    back = back.slice(0, -1);
    if (pos) void view?.goTo(pos).catch(failed);
  }

  async function follow(href: string, section: number) {
    if (/^(https?|mailto):/i.test(href)) return openUrl(href);
    const pos = await api.link(id, section, href);
    if (pos) jump(pos);
    else toast.show('This link does not lead anywhere');
  }

  function toggle(name: NonNullable<typeof panel>) {
    const next = panel === name ? null : name;
    view?.clearSelection(); // Reports an empty selection, which also closes the panel.
    panel = next;
    active = null;
    if (panel === 'search') setTimeout(() => searchBox?.select());
  }

  async function search() {
    const q = query;
    const found = q.trim().length > 1 ? await api.search(id, q) : null;
    if (q === query) hits = found;
  }

  const SIZE_NAMES: Size[] = ['small', 'medium', 'large'];
  function resize(step: number) {
    if (pdf) setStyle({ zoom: Math.min(2.5, Math.max(0.6, Math.round((style.zoom + step * 0.1) * 10) / 10)) });
    else setStyle({ size: SIZE_NAMES[Math.min(2, Math.max(0, SIZE_NAMES.indexOf(style.size) + step))] });
  }

  function onKey(e: KeyboardEvent) {
    if ((e.target as Element | null)?.matches?.('input, textarea')) return;
    const command = e.metaKey || e.ctrlKey;
    // Shift with arrows extends a selection. Enter and Space press a focused button.
    if (e.altKey || (e.shiftKey && e.key.startsWith('Arrow'))) return;
    if (e.key === ' ' && (e.target as Element | null)?.matches?.('button')) return;
    const actions: Record<string, () => void> = command
      ? {
          KeyF: () => toggle('search'),
          Equal: () => resize(1),
          Minus: () => resize(-1),
          BracketLeft: goBack,
        }
      : {
          ArrowRight: () => view?.next(),
          ArrowDown: () => view?.next(),
          PageDown: () => view?.next(),
          Space: () => (e.shiftKey ? view?.prev() : view?.next()),
          ArrowLeft: () => view?.prev(),
          ArrowUp: () => view?.prev(),
          PageUp: () => view?.prev(),
          Escape: () => {
            view?.clearSelection();
            active = null;
            panel = null;
          },
          KeyH: () => {
            if (active) void removeActive();
            else if (selected || view?.selectAtPointer()) void highlight();
          },
          KeyC: () => toggle('contents'),
        };
    // Physical keys, so shortcuts also work with a Russian keyboard layout.
    const action = actions[e.code];
    if (!action) return;
    e.preventDefault();
    action();
  }

  // ---- Highlights -----------------------------------------------------------------------

  async function refreshHighlights() {
    highlights = (await api.highlights()).filter((h) => h.book === id);
    view?.setHighlights(highlights);
  }

  async function highlight() {
    if (!selected) return;
    const { section, start, end, box } = selected;
    try {
      const h = await api.addHighlight({ book: id, section, start, end });
      await refreshHighlights();
      view?.clearSelection();
      active = { id: h.id, box };
    } catch (e) {
      failed(e);
    }
  }

  async function removeActive() {
    const h = marked;
    active = null;
    if (h) await deleteWithUndo(h, refreshHighlights).catch(failed);
  }

  async function copy(text: string) {
    await navigator.clipboard.writeText(text.replace(/\s+/g, ' ').trim());
    toast.show('Copied');
  }

  /** Beside the sentence when there is a margin, else in the strip under the page. */
  function beside(box: Box, tall: number): string {
    if (!place || place.margin === null) return 'left:50%;bottom:10px;transform:translateX(-50%)';
    const top = Math.min(Math.max(box.top - 8, 64), Math.max(64, height - tall - 72));
    return `left:${place.margin + MARGIN_GAP}px;top:${top}px`;
  }
  const strip = $derived(place?.margin === null);

  // ---- Life cycle -----------------------------------------------------------------------

  $effect(() => {
    const next = style;
    const target = view;
    // Laying out again reports a new place, which must not run this effect again.
    untrack(() => target?.setStyle(next));
  });

  onMount(() => {
    let gone = false;
    const events = {
      place: onPlace,
      select: (s: Selected | null) => {
        selected = s;
        active = null;
        panel = null;
      },
      highlight: (hid: string, box: Box) => (active = { id: hid, box }),
      link: (href: string, section: number) => void follow(href, section).catch(failed),
      key: onKey,
    };
    (async () => {
      let book = await api.open(id);
      let made: BookView;
      if (book.book.format === 'pdf') {
        const { ensureIndexed, PdfView } = await import('./lib/pdf-view');
        if (!book.book.indexed) {
          await ensureIndexed(book.book, (done) => (status = `Reading the PDF… ${Math.round(done * 100)}%`));
          book = await api.open(id);
        }
        if (gone) return;
        made = new PdfView(host, book, style, events);
      } else {
        if (gone) return;
        made = new EpubView(host, book, style, events);
      }
      open = book;
      highlights = book.highlights;
      shownSince = performance.now();
      if (at && book.position) back = [book.position];
      view = made;
      await made.goTo(at?.pos ?? book.position ?? { section: 0, offset: 0 }, at?.mark);
      status = '';
    })().catch((e) => (status = String(e)));

    const timer = setInterval(flushReading, 5000);
    const visibility = () => {
      // Time spent hidden does not count.
      if (document.hidden) shownFor += performance.now() - shownSince;
      shownSince = performance.now();
    };
    document.addEventListener('visibilitychange', visibility);
    return () => {
      gone = true;
      flushReading();
      clearInterval(timer);
      document.removeEventListener('visibilitychange', visibility);
      view?.destroy();
    };
  });
</script>

<svelte:window onkeydown={onKey} bind:innerHeight={height} />

<div class="reader">
  <div class="bar" data-tauri-drag-region>
    <button class="btn" onclick={library}><Icon name="left" />Library</button>
    <button class={['btn', panel === 'contents' && 'on']} aria-expanded={panel === 'contents'} onclick={() => toggle('contents')}><Icon name="list" />Contents</button>
    {#if back.length}<button class="btn" onclick={goBack}><Icon name="back" />Return</button>{/if}
    <span class="space" data-tauri-drag-region></span>
    <button class={['btn icon', panel === 'search' && 'on']} aria-label="Search this book" aria-expanded={panel === 'search'} onclick={() => toggle('search')}><Icon name="search" /></button>
    <button class="btn" disabled={!open} onclick={() => allHighlights(open!.book)}>Highlights</button>
    <button class={['btn aa', panel === 'style' && 'on']} aria-label="Text and theme" aria-expanded={panel === 'style'} onclick={() => toggle('style')}>Aa</button>
  </div>

  <div class="page">
    <div class="host" bind:this={host}></div>
    {#if status}<p class="status mute">{status}</p>{/if}
    {#if !pdf}
      <button class="btn turn mute" aria-label="Previous page" onclick={() => view?.prev()}><Icon name="left" size={22} /></button>
    {/if}
  </div>

  <footer class="mute">
    <span class="where">{chapter?.title ?? open?.book.title ?? ''}</span>
    <span>{pdf && place ? `Page ${place.page} of ${place.pages}` : (progress?.left ?? '')}</span>
    <span class="space"></span>
    <button class="btn" onclick={() => view?.next()}>Next page<Icon name="right" /></button>
  </footer>
  <div class="progress" aria-hidden="true" style:width="{(progress?.share ?? 0) * 100}%"></div>
</div>

{#if panel === 'contents' && open}
  <nav class="card panel contents" aria-label="Contents">
    {#each open.chapters as c (c.index)}
      <button class={['btn', c.index === chapter?.index && 'on', c.kind !== 'body' && 'mute']} style:padding-left="{12 + c.depth * 16}px" onclick={() => jump(c.start)}>{c.title}</button>
    {:else}
      <p class="mute">This book has no table of contents.</p>
    {/each}
    <button class="btn mute read" onclick={() => markRead().catch(failed)}>Mark as read up to this page</button>
  </nav>
{:else if panel === 'search'}
  <div class="card panel search">
    <label class="field">
      <Icon name="search" />
      <input type="text" aria-label="Search this book" placeholder="Search this book" bind:this={searchBox} bind:value={query} oninput={() => search().catch(failed)}
        onkeydown={(e) => e.key === 'Escape' && (panel = null)} />
    </label>
    {#if hits}
      <p class="mute">{hits.length >= 300 ? 'The first 300 results' : hits.length === 1 ? '1 result' : hits.length ? `${hits.length} results` : 'Nothing found'}</p>
      <div class="hits">
        {#each hits as hit (`${hit.section}:${hit.start}`)}
          <button class="hit" onclick={() => jump({ section: hit.section, offset: hit.start }, hit)}>
            <small class="mute">{hit.chapter ?? ''}</small>
            …{hit.before}<b>{hit.exact}</b>{hit.after}…
          </button>
        {/each}
      </div>
    {/if}
  </div>
{:else if panel === 'style'}
  <div class="card panel style">
    <span>Page</span>
    <div>
      {#each [['light', 'Day'], ['sepia', 'Sepia'], ['dark', 'Night']] as const as [theme, name] (theme)}
        <button class="btn paper" aria-pressed={chosen.theme === theme} style:background={THEMES[theme as Theme].page} style:color={THEMES[theme as Theme].ink}
          onclick={() => setStyle({ theme })}>{name}</button>
      {/each}
    </div>
    <button class="btn" aria-pressed={chosen.theme === 'system'} onclick={() => setStyle({ theme: 'system' })}>Follow macOS</button>
    {#if pdf}
      <span>Zoom</span>
      <div>
        <button class="btn" aria-label="Zoom out" onclick={() => resize(-1)}>−</button>
        <button class="btn" onclick={() => setStyle({ zoom: 1 })}>{Math.round(style.zoom * 100)}%</button>
        <button class="btn" aria-label="Zoom in" onclick={() => resize(1)}>+</button>
      </div>
    {:else}
      <span>Text size</span>
      <div>
        {#each [['small', 'Small'], ['medium', 'Medium'], ['large', 'Large']] as const as [size, name] (size)}
          <button class="btn" aria-pressed={style.size === size} onclick={() => setStyle({ size })}>{name}</button>
        {/each}
      </div>
    {/if}
  </div>
{/if}

{#if selected}
  {const s = $derived(selected)}
  <div class={['card menu', strip && 'strip']} role="toolbar" aria-label="Selected text" style={beside(s.box, 96)}>
    <button class="btn" onclick={highlight}><span><i></i>Highlight</span><kbd>H</kbd></button>
    <button class="btn" onclick={() => copy(s.text)}><span>Copy</span><kbd>⌘C</kbd></button>
  </div>
{:else if active && marked}
  {const h = $derived(marked)}
  <div class={['card menu mark', strip && 'strip']} role="group" aria-label="Highlight" style={beside(active.box, 150)}>
    {#key h.id}<Note highlight={h} done={refreshHighlights} />{/key}
    <div>
      <button class="btn" onclick={() => copy(h.text)}>Copy</button>
      <button class="btn" onclick={removeActive}>Remove highlight</button>
    </div>
  </div>
{/if}

<style>
  .reader { height: 100%; display: flex; flex-direction: column; background: var(--page); position: relative; }
  .aa { font: 500 18px/20px var(--book-font); }
  .page { flex: 1; position: relative; min-height: 0; }
  .host { position: absolute; inset: 0; }
  .host :global(iframe) { position: absolute; inset: 0; width: 100%; height: 100%; border: 0; }
  .status { position: absolute; inset: 0; display: grid; place-items: center; pointer-events: none; }
  .turn { position: absolute; left: 14px; top: calc(50% - 30px); width: 44px; height: 60px; padding: 0; justify-content: center; }
  footer { height: 64px; padding: 0 20px 0 24px; display: flex; align-items: center; gap: 16px; flex: none; font-size: 13px; line-height: 18px; }
  .where { max-width: 45%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  footer .space { flex: 1; }
  footer .btn { color: var(--ink); }
  .progress { position: absolute; left: 0; bottom: 0; height: 3px; background: var(--line-strong); }

  .panel { position: fixed; top: 52px; z-index: 9; }
  .contents { left: 176px; width: 380px; max-height: calc(100% - 130px); overflow: auto; padding: 8px; display: flex; flex-direction: column; }
  .contents .btn { white-space: normal; text-align: left; padding-block: 8px; flex: none; }
  .contents p { padding: 8px 12px; }
  .read { margin-top: 8px; border-top: 1px solid var(--line); border-radius: 0 0 8px 8px; }
  .search { right: 20px; width: 400px; max-height: calc(100% - 130px); padding: 12px; display: flex; flex-direction: column; gap: 8px; }
  .search p { padding: 0 6px; font-size: 13px; }
  .hits { overflow: auto; }
  .hit { display: block; width: 100%; padding: 8px 6px; border: 0; background: none; border-radius: 8px; text-align: left; font-size: 14px; line-height: 21px; overflow-wrap: anywhere; }
  .hit:hover { background: color-mix(in srgb, var(--ink) 7%, transparent); }
  .hit small { display: block; font-size: 12px; line-height: 17px; }
  .hit b { color: var(--blue); }
  .style { right: 20px; width: 320px; padding: 20px; display: flex; flex-direction: column; gap: 10px; font: 500 14px/20px var(--ui-font); }
  .style > div { display: flex; gap: 8px; }
  .style > div + .btn { align-self: flex-start; }
  .style > div .btn { flex: 1; justify-content: center; box-shadow: inset 0 0 0 1px var(--line); }
  .style .btn.paper { min-height: 52px; }
  .style .btn[aria-pressed='true'] { box-shadow: inset 0 0 0 2px var(--blue); }

  .menu { position: fixed; z-index: 5; width: 212px; padding: 6px; display: flex; flex-direction: column; }
  .menu > .btn { justify-content: space-between; min-height: 40px; }
  .menu > .btn span { display: flex; align-items: center; gap: 10px; }
  .menu i { width: 14px; height: 14px; border-radius: 3px; background: var(--mark); box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.18); }
  kbd { font: 500 13px/18px var(--ui-font); color: var(--mute); }
  .mark { width: 316px; padding: 12px; gap: 8px; }
  .mark > div { display: flex; margin-left: -6px; }
  .strip { flex-direction: row; width: auto; }
  .strip.mark { width: min(520px, 92vw); align-items: center; }
  .strip.mark > div { flex: none; }
</style>
