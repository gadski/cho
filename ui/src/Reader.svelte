<script lang="ts">
  import { onMount, setContext, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { api, BARE, onPage, openUrl, type Book, type Highlight, type Hit, type OpenBook, type Pos, type Side } from './lib/api';
  import type { Span } from './lib/anchors';
  import { assist, type Follow, type Moment, type Page, type Part, type Quote, type Range, type Settings } from './lib/assist';
  import { Conversation } from './lib/conversation.svelte';
  import { charm } from './lib/charm';
  import { idle, type Move } from './lib/idle';
  import { MARGIN_GAP, THEMES, type Size, type Theme } from './lib/design';
  import type { BookView, Box, Place, Selected, Shown, Spot, Style } from './lib/view';
  import { deleteWithUndo, minutesLeft } from './lib/actions';
  import { earlier, letters, pageAt, percent, share } from './lib/progress';
  import { toast } from './lib/toast.svelte';
  import { EpubView } from './lib/epub-view';
  import { WordHint } from './lib/word-hint.svelte';
  import Answer, { type Card } from './Answer.svelte';
  import ChapterEnd from './ChapterEnd.svelte';
  import CheckPdf, { type CheckState } from './CheckPdf.svelte';
  import Chat from './Chat.svelte';
  import Icon from './Icon.svelte';
  import Panda, { PANDA_RATIO, type Mood } from './Panda.svelte';
  import Note from './Note.svelte';
  import Pencil from './Pencil.svelte';

  let { id, at, style, chosen, setStyle, library, allHighlights, vocabulary, memories }: {
    id: string;
    at?: { pos: Pos; mark?: Span };
    /** What is on screen; `chosen` still says "system" when the theme follows macOS. */
    style: Shown;
    chosen: Style;
    setStyle: (change: Partial<Style>) => void;
    library: () => void;
    allHighlights: (reading: Book) => void;
    vocabulary: (reading: Book) => void;
    memories: (reading: Book) => void;
  } = $props();

  let host: HTMLElement;
  let view = $state.raw<BookView | null>(null);
  let open = $state.raw<OpenBook | null>(null);
  let highlights = $state.raw<Highlight[]>([]);
  let place = $state.raw<Place | null>(null);
  let selected = $state.raw<Selected | null>(null);
  /** The highlight whose window is open. A `fresh` one was just made, and its note takes the keys at once. */
  let active = $state.raw<{ id: string; box: Box; fresh?: boolean } | null>(null);
  let markTall = $state(0);
  /** Counts how often the text took a new place. */
  let drawn = $state(0);
  /** Where notes are written in the right margin, in window coordinates. */
  let written = $state.raw<{ top: number; bottom: number }[]>([]);
  let panel = $state<'contents' | 'search' | 'style' | null>(null);
  let status = $state('Opening…');
  let back = $state.raw<Pos[]>([]);
  let query = $state('');
  let hits = $state.raw<Hit[] | null>(null);
  let searchBox = $state<HTMLInputElement>();
  let height = $state(0);
  let width = $state(0);

  // The assistant. Reading never waits for any of it.
  // svelte-ignore state_referenced_locally
  const talk = new Conversation(id);
  const hint = new WordHint();
  let settings = $state.raw<Settings | null>(null);
  let parts = $state.raw<Part[]>([]);
  let card = $state.raw<Card | null>(null);
  let cardTall = $state(0);
  let cardThinking = $state(false);
  let chat = $state(false);
  /** The chat panel shows the settings. */
  let options = $state(false);
  setContext('vocabulary', () => vocabulary(open!.book));
  setContext('memories', () => memories(open!.book));
  setContext('connect', () => {
    card = null;
    chat = options = true;
  });
  let quote = $state.raw<Quote | null>(null);
  let following = $state.raw<Follow | null>(null);
  let moment = $state.raw<{ part: number; moment: Moment; box: Box } | null>(null);
  /** The summary and quiz of a chapter. It stays loaded while the reader looks up a passage. */
  let end = $state<{ part: number; open: boolean } | null>(null);
  /** Parts with main points and a quiz to come back to. The contents offer them. */
  let ready = $state.raw<number[]>([]);
  /** Chapters whose end was already shown, so turning back and forth does not repeat it. */
  const ended = new SvelteSet<number>();

  /** The original pages of a PDF are on screen, not its text as a book. */
  let printed = $state(false);
  let check = $state<CheckState>('none');
  let checking = $state('');
  const marked = $derived(highlights.find((h) => h.id === active?.id));
  /** The same, if it has a passage to explain. */
  const passage = $derived(marked && !onPage(marked) ? marked : undefined);
  const chapter = $derived.by(() => {
    if (!open || !place) return null;
    // A page belongs to the last chapter that starts on or before it.
    const { section, start, end } = place;
    const last = Math.max(start, end - 1);
    return open.chapters.findLast((c) => c.start.section < section || (c.start.section === section && c.start.offset <= last)) ?? null;
  });
  const progress = $derived.by(() => {
    if (!open || !place) return null;
    const { sections, pages, book } = open;
    const first = { section: 0, offset: 0 };
    const here = { section: place.section, offset: place.end };
    const last = { section: sections.length, offset: 0 };
    const at = { section: place.section, offset: place.start };
    return {
      book: share(sections, first, last, here, true),
      chapter: chapter ? share(sections, chapter.start, chapter.end, here) : 0,
      left: chapter && (!printed || book.reflowed) ? minutesLeft(letters(sections, here, chapter.end)) : '',
      page: printed ? place : pageAt(sections, pages, at, place.last),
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
      for (const r of place.rest ?? []) void api.recordReading(id, r.section, r.start, r.end, shownFor).catch(console.error);
    }
    shownSince = now;
  }

  function onPlace(next: Place, moved: boolean) {
    flushReading();
    shownFor = 0;
    place = next;
    drawn++;
    active = null;
    if (moved) turned();
    if (moved) void api.setPosition(id, { section: next.section, offset: next.start }).catch(console.error);
  }

  async function markRead() {
    if (!place) return;
    await api.markRead(id, { section: place.section, offset: place.end });
    panel = null;
    toast.show('Marked as read up to this page');
  }

  /** Shows a PDF as a book or as its original pages, at the same place. */
  async function show(asPrinted: boolean) {
    if (!open || !view || !place || asPrinted === printed) return;
    const at = { section: place.section, offset: place.start };
    flushReading();
    selected = active = card = moment = null;
    panel = null;
    const old = view;
    view = null;
    old.destroy();
    printed = asPrinted;
    void api.setSetting(`printed:${id}`, asPrinted).catch(console.error);
    view = await makeView({ ...open, highlights });
    await view.goTo(at);
  }

  /** Shows pages that Claude has repaired. The place on screen moves along with the text. */
  async function showRepaired(count: number) {
    // Not under a selection, a note or an open answer.
    while (selected || active || card) await new Promise((r) => setTimeout(r, 1000));
    if (!open || !view || !place) return;
    flushReading();
    await api.setPosition(id, { section: place.section, offset: place.start });
    const book = await api.open(id);
    const old = view;
    view = null;
    place = moment = null;
    back = [];
    hits = null;
    old.destroy();
    open = book;
    highlights = book.highlights;
    parts = await api.parts(id);
    view = await makeView(book);
    await view.goTo(book.position ?? { section: 0, offset: 0 });
    void talk.load(page()).catch(console.error);
    toast.show(count === 1 ? 'Claude corrected a page' : `Claude corrected ${count} pages`);
  }

  async function makeView(book: OpenBook): Promise<BookView> {
    if (!printed) return new EpubView(host, book, style, events);
    const { PdfView } = await import('./lib/pdf-view');
    return new PdfView(host, book, style, events);
  }

  // ---- Moving around --------------------------------------------------------------------

  const failed = (e: unknown) => toast.show(String(e));

  function jump(pos: Pos, mark?: Span) {
    if (end) end.open = false;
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
    if (panel === 'contents') void assist.ready(id).then((r) => (ready = r)).catch(console.error);
    if (panel === 'search') setTimeout(() => searchBox?.select());
  }

  async function search() {
    const q = query;
    const found = q.trim().length > 1 ? await api.search(id, q) : null;
    if (q === query) hits = found;
  }

  const SIZE_NAMES: Size[] = ['small', 'medium', 'large'];
  function resize(step: number) {
    if (printed) setStyle({ zoom: Math.min(2.5, Math.max(0.6, Math.round((style.zoom + step * 0.1) * 10) / 10)) });
    else setStyle({ size: SIZE_NAMES[Math.min(2, Math.max(0, SIZE_NAMES.indexOf(style.size) + step))] });
  }

  function onKey(e: KeyboardEvent) {
    if ((e.target as Element | null)?.matches?.('input, textarea, select')) return;
    if (end?.open) {
      if (e.key === 'Escape') end.open = false;
      return;
    }
    const command = e.metaKey || e.ctrlKey;
    // Shift with arrows extends a selection. Enter and Space press a focused button.
    if (e.altKey || (e.shiftKey && e.key.startsWith('Arrow'))) return;
    if (e.key === ' ' && (e.target as Element | null)?.matches?.('button, [role=button]')) return;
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
            if (card) card = null;
            else if (!selected && !active && !panel) chat = false;
            view?.clearSelection();
            active = null;
            panel = null;
          },
          KeyE: () => about('explain'),
          KeyT: () => about('translate'),
          KeyA: () => about('ask'),
          KeyD: () => toggleChat(),
          KeyN: () => writeHere(),
          KeyM: () => {
            if (active) active = { ...active, fresh: true };
            else if (selected || view?.selectAtPointer()) void highlight(BARE);
          },
          KeyH: () => {
            if (active && marked && !passage) return;
            if (active) void removeActive();
            else if (selected || view?.selectAtPointer()) void highlight();
          },
          KeyC: () => toggle('contents'),
          KeyO: () => void (open?.book.reflowed && show(!printed).catch(failed)),
        };
    // Physical keys, so shortcuts also work with a Russian keyboard layout.
    const action = actions[e.code];
    if (!action) return;
    e.preventDefault();
    action();
  }

  // ---- The assistant ---------------------------------------------------------------------

  const page = (): Page => ({ section: place!.section, start: place!.start, end: place!.end });

  let cards = 0;
  function openCard(kind: Card['kind'], at: Quote | null, box: Box, more: Pick<Card, 'comment' | 'part' | 'beside'> = {}) {
    card = { key: `card-${++cards}`, kind, at, box, ...more };
    cardTall = 0;
    cardThinking = false;
    active = null;
    moment = null;
  }

  /** Explains, translates or asks about what is selected, or the sentence under the pointer. */
  function about(kind: 'explain' | 'translate' | 'ask' | 'opinion', comment?: string) {
    let at: (Spot & { text: string; box: Box }) | null = selected;
    if (active && marked && !passage) return;
    if (active && marked) at = { ...marked, box: active.box };
    if (!at && view?.selectAtPointer()) at = selected;
    if (!at) return;
    const { section, start, end, text, box } = at;
    if (kind === 'explain' || kind === 'translate') hint.asked(text);
    if (kind === 'ask' && chat) quote = { section, start, end, text };
    else openCard(kind, { section, start, end, text }, box, { comment });
  }
  /** Asks cho about a note. One on the page has no passage, only a line that it stands beside. */
  function think(note: string) {
    if (passage) return about('opinion', note);
    const { section, start, end } = marked!;
    openCard('opinion', null, active!.box, { comment: note, beside: { section, start, end } });
  }

  function toggleChat() {
    chat = !chat;
    options = false;
    card = null;
    moment = null;
  }

  async function changeSettings(change: Partial<Settings>) {
    settings = { ...settings!, ...change };
    if (change.charm === false) moment = null;
    settings = await assist.settings(change);
  }

  $effect(() => view?.mark(card ? card.at : quote));

  let turnTimer: ReturnType<typeof setTimeout> | undefined;
  function turned() {
    card = null;
    moment = null;
    clearTimeout(turnTimer);
    // Flipping through pages asks for nothing.
    turnTimer = setTimeout(() => void look().catch(console.error), 500);
  }

  /** Learns how the chapter stands, and lets the charm speak if it has something for this page. */
  async function look() {
    const at = page();
    const found = await assist.follow(id, at);
    if (at.section !== place?.section || at.start !== place.start) return;
    const before = following;
    following = found;
    if (end && found.part !== end.part && !end.open && !(printed && found.part === end.part + 1)) end = null;
    if (printed && before && before.part !== null && before.status !== 'none' && found.part === before.part + 1) {
      end = { part: before.part, open: false };
    }
    const next = found.moments[0];
    if (!next || homeless || !charm.mayGlow() || selected || active || panel || card || chat || end?.open) return;
    const box = view?.boxOf(next);
    if (!box || found.part === null) return;
    moment = { part: found.part, moment: next, box };
    charm.glowed();
    void assist.momentShown({ book: id, part: found.part }, next.index, false);
  }

  function touchCharm() {
    if (!moment) return toggleChat();
    const { part, moment: m, box } = moment;
    void assist.momentShown({ book: id, part }, m.index, true);
    openCard(m.ask ? 'question' : 'comment', { section: m.section, start: m.start, end: m.end, text: m.text }, box, { comment: m.comment, part });
  }

  /** True when the page is the last of a chapter whose summary is ready or under way. */
  const endsChapter = $derived.by(() => {
    const at = following;
    // In a scrolling PDF the next chapter often begins on the same page. The footer offers it there.
    if (printed || !at || at.part === null || at.status === 'none' || !place || ended.has(at.part) || !parts[at.part]) return false;
    return letters(open!.sections, { section: place.section, offset: place.end }, parts[at.part].end) <= 2;
  });
  function forward(): boolean {
    if (!endsChapter) return false;
    showEnd(following!.part!);
    return true;
  }
  function showEnd(part: number) {
    ended.add(part);
    if (end?.part === part) end.open = true;
    else end = { part, open: true };
    view?.clearSelection();
    card = moment = null;
    panel = null;
    flushReading();
  }
  const herePart = $derived.by(() => {
    if (!place) return -1;
    const { section, start, end } = place;
    const last = Math.max(start, end - 1);
    return parts.findLastIndex((p) => p.start.section < section || (p.start.section === section && p.start.offset <= last));
  });
  /** The part to offer beside each entry of the contents. A part can join several entries, and is named after one. */
  const readyAt = $derived(new Map(ready.flatMap((i) => {
    const p = parts[i];
    if (!p || !open) return [];
    const inside = open.chapters.filter((c) => !earlier(c.start, p.start) && earlier(c.start, p.end));
    const entry = inside.find((c) => c.title === p.title) ?? inside[0];
    return entry ? [[entry.index, i] as const] : [];
  })));
  const nextPart = $derived(end ? parts.find((p, i) => i > end!.part && p.kind === 'body') : undefined);
  const markedIn = (part: Part) => highlights.filter((h) => !onPage(h) &&
    (h.section > part.start.section || (h.section === part.start.section && h.start >= part.start.offset)) &&
    (h.section < part.end.section || (h.section === part.end.section && h.start < part.end.offset)));

  // ---- Highlights -----------------------------------------------------------------------

  async function refreshHighlights() {
    highlights = (await api.highlights()).filter((h) => h.book === id);
    view?.setHighlights(highlights);
  }

  /** Saves what is selected and opens its note. With `BARE` the passage gets no colour. */
  async function highlight(color?: string) {
    if (!selected) return;
    const { section, start, end, box } = selected;
    try {
      const h = await api.addHighlight({ book: id, section, start, end, color });
      await refreshHighlights();
      view?.clearSelection();
      active = { id: h.id, box, fresh: true };
    } catch (e) {
      failed(e);
    }
  }

  /** Opens a new note in a margin, about no sentence. */
  async function writeOnPage(side: Side, y: number) {
    const at = view?.textAt(y, side);
    if (!at) return toast.show('This page has no text that could hold a note in its place');
    try {
      const h = await api.addHighlight({ book: id, ...at, color: `page-${side}` });
      await refreshHighlights();
      view?.clearSelection();
      const box = view?.boxOf(h);
      if (box) active = { id: h.id, box: { ...box, top: y - 12, bottom: y + 12 }, fresh: true };
    } catch (e) {
      failed(e);
    }
  }
  /** The same without a double click: at the pointer if it is beside the text, else at the top of the right margin. */
  function writeHere(point = view?.pointerAt()) {
    if (!place) return;
    if (point && point.x < place.before) void writeOnPage('left', point.y);
    else if (point && place.margin !== null && point.x > place.margin) void writeOnPage('right', point.y);
    else void writeOnPage('right', REST_TOP + 60);
  }

  /** Turns a comment into a highlight with a note. */
  async function colour(h: Highlight) {
    await api.updateHighlight(h.id, { color: 'yellow' }).then(refreshHighlights).catch(failed);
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

  const STRIP = 'left:calc((100vw - var(--side)) / 2);bottom:10px;transform:translateX(-50%)';
  /** Menus and answers stay this far down, so that the panda fits above them. */
  const CARD_TOP = 110;
  const topOf = (box: Box, tall: number) => Math.min(Math.max(box.top - 8, CARD_TOP), Math.max(CARD_TOP, height - tall - 72));
  /** Beside the sentence when there is a margin, else in the strip under the page. */
  function beside(box: Box, tall: number, left = false): string {
    if (!place || place.margin === null) return STRIP;
    if (left) return `left:${place.before - MARGIN_GAP - 316}px;top:${topOf(box, tall)}px`;
    return `left:${place.margin + MARGIN_GAP}px;top:${topOf(box, tall)}px`;
  }
  /** The height of the menu for selected text: 40px for each row, and the hint under them. */
  const menuTall = $derived(hint.shown ? 310 : 252);
  /** A note in the left margin opens there, if its window fits. */
  const atLeft = $derived(!!marked && onPage(marked) === 'left' && !!place && place.before >= MARGIN_GAP + 316);
  /** What a menu or an answer covers of a margin. The notes there make room for it. */
  const covered = $derived.by(() => {
    if (!place || strip) return null;
    const [box, tall] = card ? [card.box, cardTall] : selected ? [selected.box, menuTall] : active && marked ? [active.box, markTall] : [];
    if (!box) return null;
    const top = topOf(box, tall!);
    return { side: !card && !selected && atLeft ? 'left' as const : 'right' as const, top: top - (card ? 44 : 0), bottom: top + tall! };
  });
  /** Opens a note that was clicked in the margin, ready to be changed. */
  function openNote(h: Highlight) {
    const box = view?.boxOf(h);
    if (!box) return;
    view?.clearSelection();
    card = moment = null;
    active = { id: h.id, box, fresh: true };
  }

  /** The panda rests in a 48px square, which ends above the menus. */
  const REST_TOP = 58;
  const strip = $derived(place?.margin === null);

  /** A wide window makes room for the chat. A narrow one lets it cover the page. */
  const side = $derived(chat && width >= 900 ? 392 : 0);

  /** The panda rests at the top of the margin with its chin on the first line, and sits by its sentence or on the edge of the open card. */
  const panda = $derived.by((): { mood: Mood; size: number; style: string } => {
    const mood: Mood = card ? (cardThinking ? 'thinking' : 'open') : moment ? 'comment' : 'rest';
    const size = { rest: 38, comment: 34, thinking: 30, open: 44 }[mood];
    if (!place) return { mood, size, style: '' };
    if (place.margin === null) return { mood, size, style: `left:${width - side - (moment ? 66 : 61)}px;top:${moment ? 56 : REST_TOP}px` };
    const left = place.margin + MARGIN_GAP;
    if (card) {
      // The paws hang over the edge. Without them the chin rests on it.
      const above = size * PANDA_RATIO - (mood === 'open' ? 6 : 1);
      return { mood, size, style: `left:${left + 14}px;top:${topOf(card.box, cardTall) - above}px;width:${size}px;height:${size * PANDA_RATIO}px` };
    }
    if (moment) {
      // It does not sit on what the reader wrote. Then it only wakes up where it rests.
      const top = Math.max(56, (moment.box.top + moment.box.bottom) / 2 - 29);
      const busy = written.some((w) => w.top < top + 58 && w.bottom > top);
      return { mood, size, style: `left:${left - 8}px;top:${busy ? REST_TOP - 5 : top}px` };
    }
    return { mood, size, style: `left:${left - 3}px;top:${REST_TOP}px` };
  });
  /** Changes when the panda takes another place, where it rises. */
  const perch = $derived(`${side} ${card ? card.key : moment ? `${moment.part}.${moment.moment.index}` : ''}`);

  /** A PDF page that is zoomed in leaves no place that is free of text. */
  const homeless = $derived(!!place && strip && !place.gutter);
  const asleep = $derived(!!settings?.charm && !status && !homeless && panda.mood === 'rest' && !chat && !panel && !selected && !active && !end?.open);
  let move = $state<Move | null>(null);
  const spot = $derived(place && `${place.section} ${place.start}`);
  $effect(() => {
    void spot; // Each page starts with a pause, so nothing moves while the reader flips.
    if (asleep) return idle((next) => (move = next));
  });

  // ---- Life cycle -----------------------------------------------------------------------

  $effect(() => {
    const next = style;
    const target = view;
    // Laying out again reports a new place, which must not run this effect again.
    untrack(() => target?.setStyle(next));
  });

  const events = {
    place: onPlace,
    select: (s: Selected | null) => {
      // The layout can move under an open card, which then only follows its passage.
      if (s && card?.at && s.section === card.at.section && s.start === card.at.start && s.end === card.at.end) {
        card = { ...card, box: s.box };
      } else card = null;
      selected = s;
      hint.selected(s);
      active = null;
      panel = null;
      moment = null;
    },
    margin: (side: Side, y: number) => void writeOnPage(side, y),
    highlight: (hid: string, box: Box) => {
      active = { id: hid, box };
      card = moment = null;
    },
    drawn: () => void drawn++,
    link: (href: string, section: number) => void follow(href, section).catch(failed),
    key: onKey,
    forward,
  };

  onMount(() => {
    let gone = false;
    (async () => {
      let book = await api.open(id);
      if (!book.book.indexed) {
        const { ensureIndexed } = await import('./lib/pdf-view');
        await ensureIndexed(book.book, (done) => (status = `Reading the PDF… ${Math.round(done * 100)}%`));
        book = await api.open(id);
      }
      const pdf = book.book.format === 'pdf';
      printed = pdf && (!book.book.reflowed || (await api.setting<boolean>(`printed:${id}`)) === true);
      const made = await makeView(book);
      if (gone) return made.destroy();
      open = book;
      highlights = book.highlights;
      shownSince = performance.now();
      if (at && book.position) back = [book.position];
      view = made;
      await made.goTo(at?.pos ?? book.position ?? { section: 0, offset: 0 }, at?.mark);
      status = '';
      // Without the assistant the reader still works, so nothing here may stop it.
      const ask = (work: Promise<unknown>) => void work.catch(console.error);
      ask(assist.status().then((s) => (settings = s.settings)));
      ask(api.parts(id).then((p) => (parts = p)));
      ask(assist.open(id));
      ask(hint.load());
      ask(talk.load(page()));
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
      clearTimeout(turnTimer);
      document.removeEventListener('visibilitychange', visibility);
      view?.destroy();
    };
  });
</script>

<svelte:window onkeydown={onKey} bind:innerHeight={height} bind:innerWidth={width} />

<!-- Both arrows come from here, so that they stay a pair. At the ends of the book one is dimmed but keeps its place and focus. -->
{#snippet turn(way: 'left' | 'right', name: string, off: boolean, go: () => void)}
  <button class={['btn turn mute', way]} aria-label={name} aria-disabled={off} title="{name} {way === 'left' ? '←' : '→'}"
    onclick={go} onwheel={(e) => view?.wheel(e)}><Icon name={way} size={22} /></button>
{/snippet}

<div class="all" style:--side="{side}px">
<div class="reader">
  <div class="bar" data-tauri-drag-region>
    <button class="btn" onclick={library}><Icon name="left" />Library</button>
    <button class={['btn', panel === 'contents' && 'on']} aria-expanded={panel === 'contents'} onclick={() => toggle('contents')}><Icon name="list" />Contents</button>
    {#if back.length}<button class="btn" onclick={goBack}><Icon name="back" />Return</button>{/if}
    <span class="space" data-tauri-drag-region></span>
    {#if progress}
      <span class="read-share mute" data-tauri-drag-region>{percent(progress.book)}% of the book</span>
      <span class="space" data-tauri-drag-region></span>
    {/if}
    {#if open?.book.reflowed}
      <button class={['btn', printed && 'on']} aria-pressed={printed} title="O" onclick={() => void show(!printed).catch(failed)}>Original pages</button>
    {/if}
    <button class="btn icon write" aria-label="Write on this page" title="Write on this page (N), or double-click a margin" disabled={!place} onclick={() => writeHere(null)}><Icon name="pencil" /></button>
    <button class={['btn icon', panel === 'search' && 'on']} aria-label="Search this book" aria-expanded={panel === 'search'} onclick={() => toggle('search')}><Icon name="search" /></button>
    <button class="btn" disabled={!open} onclick={() => allHighlights(open!.book)}>Highlights</button>
    <button class={['btn aa', panel === 'style' && 'on']} aria-label="Text and theme" aria-expanded={panel === 'style'} onclick={() => toggle('style')}>Aa</button>
    <button class={['btn outline', chat && 'on']} aria-pressed={chat} disabled={!settings} title="D" onclick={toggleChat}>Discuss the book</button>
  </div>

  <div class="page">
    <div class="host" bind:this={host}></div>
    {#if status}<p class="status mute">{status}</p>{/if}
    {@render turn('left', 'Previous page', !place || place.first, () => view?.prev())}
    {@render turn('right', endsChapter ? 'Main points and quiz' : 'Next page', !place || (place.last && !endsChapter), () => view?.next())}
  </div>

  <footer class="mute">
    <span class="where">{chapter?.title ?? open?.book.title ?? ''}</span>
    <span class="left">{progress?.left ?? ''}</span>
    {#if checking}<span class="left">{checking}</span>{/if}
    <span class="space"></span>
    {#if end && !end.open}<button class="btn" onclick={() => (end!.open = true)}>{ended.has(end.part) ? 'Back to the main points and quiz' : 'Main points and quiz of the last chapter'}</button>{/if}
    {#if progress}<span class="number">Page {progress.page.page} of {progress.page.pages}</span>{/if}
  </footer>
  <!-- The book at the top, the chapter at the bottom. -->
  <div class="progress top" aria-hidden="true" style:width="{(progress?.book ?? 0) * 100}%"></div>
  <div class="progress" aria-hidden="true" style:width="{(progress?.chapter ?? 0) * 100}%"></div>
</div>

{#if panel === 'contents' && open}
  <nav class="card panel contents" aria-label="Contents">
    {#each open.chapters as c (c.index)}
      {const part = $derived(readyAt.get(c.index))}
      <div class="entry">
        <button class={['btn', c.index === chapter?.index && 'on', c.kind !== 'body' && 'mute']} style:padding-left="{12 + c.depth * 16}px" onclick={() => jump(c.start)}>{c.title}</button>
        {#if part !== undefined}<button class="btn mute" aria-label="Main points and quiz of {c.title}" onclick={() => showEnd(part)}>Points and quiz</button>{/if}
      </div>
    {:else}
      <p class="mute">This book has no table of contents.</p>
    {/each}
    {#if parts[herePart]?.kind === 'body'}
      <button class="btn read" onclick={() => showEnd(herePart)}>Main points and quiz of this chapter</button>
    {/if}
    <button class="btn mute" onclick={() => markRead().catch(failed)}>Mark as read up to this page</button>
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
    {#if printed}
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
    {#if check === 'waiting'}
      <button class="btn" onclick={() => { panel = null; check = 'offer'; }}>Check doubtful pages with Claude…</button>
    {/if}
  </div>
{/if}

{#if view && !status}
  {#key view}
    <Pencil {view} notes={highlights} {drawn} margin={place?.margin ?? null} before={place?.before ?? 0} top={settings?.charm === false ? 4 : REST_TOP - 6} editing={active?.id ?? null} {covered} bind:written open={openNote}
      change={(h, note) => void api.updateHighlight(h.id, { note }).then(refreshHighlights).catch(failed)} />
  {/key}
{/if}

{#if open?.book.reflowed && settings && !status}
  <CheckPdf {id} bind:stage={check} bind:progress={checking} repaired={(n) => showRepaired(n).catch(failed)} />
{/if}

{#if card}
  {#key card.key}
    <Answer {card} {talk} {page} {strip} style={beside(card.box, cardTall)} bind:tall={cardTall} bind:thinking={cardThinking} {copy}
      close={() => { card = null; view?.clearSelection(); }} chat={() => { card = null; chat = true; }} />
  {/key}
{:else if selected}
  {const s = $derived(selected)}
  <div class={['card menu', strip && 'strip']} role="toolbar" aria-label="Selected text" style={beside(s.box, menuTall)}>
    <button class="btn" onclick={() => highlight()}><span><i></i>Highlight</span><kbd>H</kbd></button>
    <button class="btn" onclick={() => highlight(BARE)}><span>Comment</span><kbd>M</kbd></button>
    <button class="btn" onclick={() => about('explain')}><span>Explain</span><kbd>E</kbd></button>
    <button class="btn" onclick={() => about('translate')}><span>Translate</span><kbd>T</kbd></button>
    <button class="btn" onclick={() => about('ask')}><span>Ask cho</span><kbd>A</kbd></button>
    <button class="btn" onclick={() => copy(s.text)}><span>Copy</span><kbd>⌘C</kbd></button>
    {#if hint.shown}<p class="hint mute">Double-click a word to translate only that word.</p>{/if}
  </div>
{:else if active && marked}
  {const h = $derived(marked)}
  <div class={['card menu mark', strip && 'strip']} role="group" aria-label={onPage(h) ? 'Note' : h.color === BARE ? 'Comment' : 'Highlight'} style={beside(active.box, markTall, atLeft)} bind:clientHeight={markTall}>
    {#key h.id}<Note highlight={h} focus={active.fresh} done={refreshHighlights} opinion={think} />{/key}
    {#if passage}
      <div>
        <button class="btn" onclick={() => about('explain')}>Explain</button>
        <button class="btn" onclick={() => about('translate')}>Translate</button>
        <button class="btn" onclick={() => about('ask')}>Ask cho</button>
      </div>
    {/if}
    <div>
      {#if passage}<button class="btn mute" onclick={() => copy(h.text)}>Copy</button>{/if}
      {#if h.color === BARE}<button class="btn mute" onclick={() => colour(h)}>Highlight passage</button>{/if}
      <!-- The full name does not fit beside the other two. -->
      {#if h.color === BARE && !onPage(h)}<button class="btn mute" aria-label="Remove comment" onclick={removeActive}>Remove</button>
      {:else}<button class="btn mute" onclick={removeActive}>{onPage(h) ? 'Remove note' : 'Remove highlight'}</button>{/if}
    </div>
  </div>
{/if}

{#if settings?.charm && place && !status && !homeless && !(chat && strip) && !(card && strip)}
  <button class={['charm', panda.mood]} style={panda.style}
    aria-label={moment ? `cho has a ${moment.moment.ask ? 'question' : 'comment'} on this page` : 'Discuss the book'} onclick={touchCharm}>
    {#key perch}<span><Panda mood={panda.mood} size={panda.size} twitch={panda.mood === 'comment'} {move} /></span>{/key}
  </button>
{/if}

{#if chat && settings && place}
  <Chat {talk} page={{ section: place.section, start: place.start, end: place.end }} {settings} bind:quote bind:options change={(c) => changeSettings(c).catch(failed)}
    close={toggleChat} show={(q) => jump({ section: q.section, offset: q.start }, q)}
    markRead={async () => { if (place) await api.markRead(id, { section: place.section, offset: place.end }); }} />
{/if}
</div>

{#if end}
  {#key end.part}
    <div hidden={!end.open}>
      <ChapterEnd book={id} part={end.part} {talk} {page} chat={() => { end!.open = false; chat = true; options = false; }} marked={markedIn(parts[end.part])}
        next={nextPart ? { title: nextPart.title, go: () => { const to = nextPart!; end = null; jump(to.start); } } : null}
        back={() => (end!.open = false)}
        show={([section, start, stop]: Range) => jump({ section, offset: start }, { start, end: stop })} />
    </div>
  {/key}
{/if}

<style>
  .all { display: contents; }
  .reader { margin-right: var(--side); height: 100%; display: flex; flex-direction: column; background: var(--page); position: relative; }
  .aa { font: 500 18px/20px var(--book-font); }
  .page { flex: 1; position: relative; min-height: 0; }
  .host { position: absolute; inset: 0; }
  .host :global(iframe) { position: absolute; inset: 0; width: 100%; height: 100%; border: 0; }
  .status { position: absolute; inset: 0; display: grid; place-items: center; pointer-events: none; }
  /* Opaque, because a PDF that is zoomed in runs under the arrows. */
  .turn { position: absolute; top: calc(50% - 30px); width: 44px; height: 60px; padding: 0; justify-content: center; background: var(--page); }
  .turn:hover { background: color-mix(in srgb, var(--ink) 7%, var(--page)); }
  .turn.left { left: 14px; }
  .turn.right { right: 14px; }
  .turn[aria-disabled='true'] { background: var(--page); }
  .turn[aria-disabled='true'] :global(svg) { opacity: 0.3; }
  footer { height: 64px; padding: 0 20px 0 24px; display: flex; align-items: center; gap: 16px; flex: none; font-size: 13px; line-height: 18px; }
  .where { max-width: 45%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .left { white-space: nowrap; }
  .where { flex: 0 1 auto; min-width: 0; }
  footer .space { flex: 1; }
  footer .btn { flex: none; }
  footer .btn { color: var(--ink); }
  .progress { position: absolute; left: 0; bottom: 0; height: 3px; background: var(--line-strong); pointer-events: none; }
  .progress.top { top: 0; bottom: auto; }
  .bar { container-type: inline-size; }
  .read-share { font-size: 13px; line-height: 18px; white-space: nowrap; }
  /* The buttons come first. The line at the top still shows it. */
  @container (max-width: 900px) { .read-share { display: none; } }
  .number { flex: none; white-space: nowrap; font-variant-numeric: tabular-nums; }

  .panel { position: fixed; top: 52px; z-index: 9; }
  .contents { left: 176px; width: 380px; max-height: calc(100% - 130px); overflow: auto; padding: 8px; display: flex; flex-direction: column; }
  .contents .btn { white-space: normal; text-align: left; padding-block: 8px; flex: none; }
  .entry { display: flex; flex: none; }
  .entry .btn:first-child { flex: 1; min-width: 0; }
  .entry .btn + .btn { white-space: nowrap; }
  .contents p { padding: 8px 12px; }
  .read { margin-top: 8px; border-top: 1px solid var(--line); border-radius: 0 0 8px 8px; }
  .search { right: calc(20px + var(--side)); width: 400px; max-height: calc(100% - 130px); padding: 12px; display: flex; flex-direction: column; gap: 8px; }
  .search p { padding: 0 6px; font-size: 13px; }
  .hits { overflow: auto; }
  .hit { display: block; width: 100%; padding: 8px 6px; border: 0; background: none; border-radius: 8px; text-align: left; font-size: 14px; line-height: 21px; overflow-wrap: anywhere; }
  .hit:hover { background: color-mix(in srgb, var(--ink) 7%, transparent); }
  .hit small { display: block; font-size: 12px; line-height: 17px; }
  .hit b { color: var(--blue); }
  .style { right: calc(20px + var(--side)); width: 320px; padding: 20px; display: flex; flex-direction: column; gap: 10px; font: 500 14px/20px var(--ui-font); }
  .style > div { display: flex; gap: 8px; }
  .style > div + .btn { align-self: flex-start; }
  .style > div .btn { flex: 1; justify-content: center; box-shadow: inset 0 0 0 1px var(--line); }
  .style .btn.paper { min-height: 52px; }
  .style .btn[aria-pressed='true'] { box-shadow: inset 0 0 0 2px var(--blue); }

  .menu { position: fixed; z-index: 5; width: 212px; padding: 6px; display: flex; flex-direction: column; }
  .menu > .btn { justify-content: space-between; min-height: 40px; }
  .menu > .btn span { display: flex; align-items: center; gap: 10px; }
  .menu i { width: 14px; height: 14px; border-radius: 3px; background: var(--mark); box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.18); }
  .hint { margin-top: 6px; padding: 9px 12px 6px; border-top: 1px solid var(--line); font-size: 13px; line-height: 18px; }
  kbd { font: 500 13px/18px var(--ui-font); color: var(--mute); }
  .mark { width: 316px; max-height: calc(100vh - 182px); padding: 12px; gap: 8px; }
  .mark > div { display: flex; flex-flow: row wrap; flex: none; margin-left: -6px; }
  /* In a small window the other buttons need the room. The key N still works. */
  @media (max-width: 860px) { .write { display: none; } }
  .charm { position: fixed; z-index: 7; width: 58px; height: 58px; padding: 0; border: 0; border-radius: 50%; background: none; }
  .charm span { width: 100%; height: 100%; display: grid; place-items: center; border-radius: 50%; animation: pop 0.45s cubic-bezier(0.3, 0.9, 0.4, 1); }
  .charm.comment span { background: var(--tint); }
  .charm.rest { width: 48px; height: 48px; opacity: 0.75; }
  .charm.rest:hover { opacity: 1; }
  @keyframes pop { from { transform: translateY(14px) scaleY(0.4); opacity: 0; } }
  .strip { flex-flow: row wrap; width: max-content; max-width: calc(100vw - var(--side) - 24px); }
  .strip .hint { flex: 1 0 100%; }
  .strip.mark { width: min(620px, 92vw); }
</style>
