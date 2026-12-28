<script lang="ts" module>
  import type { Quote } from './lib/assist';
  import type { Box } from './lib/view';

  /** A card about one passage, standing in the margin beside it. */
  export interface Card {
    key: string;
    kind: 'translate' | 'explain' | 'ask' | 'comment' | 'opinion';
    at: Quote;
    box: Box;
    /** What cho noticed, or for `opinion` what the reader wrote. */
    comment?: string;
  }
  const TITLES = { translate: 'Translation', explain: 'Explanation', ask: 'Ask cho', comment: 'cho noticed something', opinion: 'What cho thinks' };
</script>

<script lang="ts">
  import { getContext, onMount } from 'svelte';
  import { assist, newJob, type Meaning as Defined, type Message, type Page } from './lib/assist';
  import type { Conversation } from './lib/conversation.svelte';
  import Ask from './Ask.svelte';
  import Icon from './Icon.svelte';
  import Meaning from './Meaning.svelte';
  import Messages from './Messages.svelte';
  import Panda from './Panda.svelte';
  import Problem from './Problem.svelte';
  import Prose from './Prose.svelte';

  let { card, talk, page, strip, style, tall = $bindable(0), thinking = $bindable(false), close, chat, copy, say }: {
    card: Card; talk: Conversation; page: () => Page;
    /** Under the page instead of in the margin. */
    strip: boolean;
    style: string; tall?: number; thinking?: boolean;
    close: () => void; chat: () => void; copy: (text: string) => void; say: (text: string) => void;
  } = $props();

  const vocabulary = getContext<() => void>('vocabulary');

  // A card never changes its passage: the reader makes a new one.
  // svelte-ignore state_referenced_locally
  const { key, kind, at, comment } = card;
  let answer = $state(kind === 'comment' ? (comment ?? '') : '');
  let writing = $state(false);
  let meaning = $state.raw<Defined | null>(null);
  let kept = $state(false);
  let error = $state.raw<unknown>(null);
  let question = $state('');
  let mine = $state.raw<number[]>([]);
  let askError = $state.raw<unknown>(null);
  let retry = $state.raw<(() => void) | null>(null);
  let job = '';

  const thread = $derived(talk.messages.filter((m) => mine.includes(m.id)));
  $effect(() => { thinking = (writing && !answer) || talk.thinking(key); });

  async function load() {
    if (kind !== 'translate' && kind !== 'explain') return;
    writing = true;
    error = null;
    answer = '';
    job = newJob();
    try {
      const { section, start, end } = at;
      const done = await assist.passage({ book: talk.book, task: kind, section, start, end, page: page(), job }, (e) => {
        answer = e.reset ? '' : answer + (e.text ?? '');
      });
      answer = done.text;
      kept = !!done.word;
    } catch (e) {
      error = e;
    }
    writing = false;
  }

  async function run(start: () => Promise<Message[]>) {
    askError = null;
    try {
      mine = [...mine, ...(await start()).map((m) => m.id)];
      return true;
    } catch (e) {
      askError = e;
      retry = () => void run(start);
      return false;
    }
  }

  async function send() {
    const text = question.trim();
    question = '';
    const about = mine.length ? undefined : answer || undefined;
    if (!(await run(() => talk.ask(key, page(), { text, quote: at, about })))) {
      question = text;
      retry = () => void send();
    }
  }

  onMount(() => {
    if (kind === 'opinion') void run(() => talk.ask(key, page(), { text: comment!, quote: at, comment: true }));
    else void load();
    if (kind !== 'translate') return;
    // The dictionary is on this Mac, so it answers first and also without a connection.
    const { section, start, end } = at;
    assist.define({ book: talk.book, section, start, end }).then((m) => (meaning = m), console.error);
  });
</script>

<aside class={['card answer', strip && 'strip']} {style} aria-label="Answer from cho" bind:clientHeight={tall}>
  <header>
    {#if strip}<Panda size={30} mood={thinking ? 'thinking' : 'comment'} />{/if}
    <b>{TITLES[kind]}</b>
    {#if answer && !writing}<button class="btn" onclick={() => copy(answer)}>Copy</button>{/if}
    <button class="btn icon" aria-label="Close" onclick={close}><Icon name="close" size={16} /></button>
  </header>
  <div class="body">
    {#if (strip && !meaning) || kind === 'ask'}<p class="quote mute">{at.text}</p>{/if}
    <div class={['about', meaning && 'word']}>
      {#if meaning}<Meaning {meaning} few={strip ? 2 : 4} {say} />{/if}
      <div>
        {#if meaning}<h3>In this sentence</h3>{/if}
        {#if error}<Problem {error} retry={load} />
        {:else if answer}<div aria-live="polite"><Prose text={answer} /></div>
        {:else if writing}<p class="mute" role="status">cho is thinking</p>{/if}
      </div>
    </div>
    <Messages {talk} messages={thread} owner={key} quotes={false} tell={(m) => void run(() => talk.tell(key, page(), m))} />
    {#if askError}<Problem error={askError} retry={retry ?? undefined} />{/if}
  </div>
  <Ask bind:value={question} placeholder={mine.length || answer ? 'Ask a follow-up' : 'Ask about this passage'} focus={kind === 'ask'}
    busy={!!talk.pending || writing} {send} leave={close}
    stop={() => (writing ? void assist.stop(job) : talk.stop())} />
  {#if kept}<button class="btn more" onclick={vocabulary}>Saved to your vocabulary</button>{/if}
  {#if mine.length}<button class="btn more" onclick={chat}>Continue in the chat</button>{/if}
</aside>

<style>
  .answer { position: fixed; z-index: 6; width: 316px; padding: 12px 14px 14px; display: flex; flex-direction: column; gap: 10px; max-height: calc(100vh - 182px); }
  header { display: flex; align-items: center; gap: 4px; min-height: 36px; }
  .strip header { gap: 10px; }
  header b { flex: 1; font: 600 14px/20px var(--ui-font); color: var(--blue); }
  header .btn { min-height: 30px; padding: 0 8px; font-weight: 400; color: var(--mute); }
  header .btn.icon { width: 30px; padding: 0; }
  .body { overflow: auto; display: flex; flex-direction: column; gap: 14px; min-height: 0; margin-right: -8px; padding-right: 8px; }
  .about:not(:has(> div > *)) { display: none; }
  .body:not(:has(> :not(.about))):has(> .about:not(:has(> div > *))) { display: none; }
  .about { display: flex; flex-direction: column; gap: 14px; }
  h3 { margin: 0 0 6px; font: 500 13px/18px var(--ui-font); color: var(--mute); }
  .quote { font: 400 14px/21px var(--book-font); display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; flex: none; }
  .more { align-self: flex-start; color: var(--mute); font-weight: 400; margin: -4px 0 -6px -12px; }
  /* The page is low here, so the two stand side by side. */
  .strip .word { display: grid; grid-template-columns: 1fr 1fr; gap: 24px; }
  .strip .word > :global(section) { border: 0; padding: 0; }
  .strip { width: min(620px, calc(100vw - var(--side) - 24px)); max-height: 46vh; }
</style>
