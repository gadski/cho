<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { BARE, type Highlight } from './lib/api';
  import { assist, type Chapter, type Edit, type Point, type Page, type Question, type Range, type Verdict } from './lib/assist';
  import type { Conversation } from './lib/conversation.svelte';
  import { takeFocus } from './lib/focus';
  import Ask from './Ask.svelte';
  import Icon from './Icon.svelte';
  import Panda from './Panda.svelte';
  import Problem from './Problem.svelte';
  import Thought from './Thought.svelte';

  let { book, part, talk, page, marked, next, back, show, chat }: {
    book: string; part: number; talk: Conversation; page: () => Page;
    /** What the reader highlighted in this chapter. */
    marked: Highlight[];
    /** The next chapter's title, if there is one. */
    next: { title: string; go: () => void } | null;
    back: () => void; show: (at: Range) => void; chat: () => void;
  } = $props();

  // The reader mounts a new one for each chapter.
  // svelte-ignore state_referenced_locally
  const at = { book, part };
  let chapter = $state.raw<Chapter | null>(null);
  let error = $state.raw<unknown>(null);
  const guard = (work: Promise<unknown>) => void work.catch((e) => (error = e));

  let timer: ReturnType<typeof setTimeout> | undefined;
  async function load() {
    chapter = await assist.chapter(at);
    if (chapter.status === 'preparing') timer = setTimeout(() => guard(load()), 1500);
  }
  async function prepare() {
    error = null;
    chapter = await assist.prepare(at);
    await load();
  }
  onMount(() => {
    guard(load());
    return () => clearTimeout(timer);
  });

  // ---- Thoughts -------------------------------------------------------------------------

  /** Questions that got an answer since the chapter was loaded. */
  const answered = new SvelteSet<string>();
  let turn = $state(0);
  const unanswered = $derived((chapter?.thoughts ?? []).filter((t) => t.answer === null && !answered.has(t.question)));
  /** One question at a time, so that it does not look like a form. Those with an answer stay. */
  const asked = $derived.by(() => {
    const now = unanswered[turn % unanswered.length];
    return (chapter?.thoughts ?? []).filter((t) => t === now || !unanswered.includes(t));
  });
  let asking = $state(false);
  let askError = $state.raw<unknown>(null);
  /** For a chapter that an older cho prepared, without questions. */
  async function askMe() {
    asking = true;
    askError = null;
    try {
      chapter = await assist.askThoughts(at);
    } catch (e) {
      askError = e;
    }
    asking = false;
  }

  // ---- Main points ----------------------------------------------------------------------

  let editing = $state<{ id: string; text: string } | null>(null);
  async function saveEdit() {
    const e = editing;
    editing = null;
    if (e) chapter = await assist.editPoint(at, e.id, e.text);
  }

  interface Debate { id: string; text: string; said: { who: string; text: string }[]; busy: boolean; edits: Edit[]; error: unknown }
  let debate = $state<Debate | null>(null);
  const disagree = (id: string) => (debate = debate?.id === id ? null : { id, text: '', said: [], busy: false, edits: [], error: null });

  async function argue() {
    const d = debate!;
    const text = d.text.trim();
    const before = $state.snapshot(d.said);
    Object.assign(d, { text: '', busy: true, edits: [], error: null, said: [...before, { who: 'reader', text }] });
    void keepInView();
    try {
      const { reply, edits } = await assist.debate(at, d.id, text, before);
      d.said = [...d.said, { who: 'cho', text: reply }];
      d.edits = edits;
    } catch (e) {
      Object.assign(d, { text, said: before, error: e });
    }
    d.busy = false;
    await keepInView();
  }
  let talkBox = $state<HTMLElement>();
  const keepInView = () => tick().then(() => talkBox?.scrollIntoView({ block: 'nearest' }));
  async function accept() {
    chapter = await assist.accept(at, $state.snapshot(debate!.edits));
    debate = null;
  }
  const claim = (id: string) => chapter?.points?.find((p) => p.id === id)?.text ?? '';

  // ---- Quiz -----------------------------------------------------------------------------

  interface Quiz {
    questions: Question[]; step: number; right: number;
    chosen: number | null;
    answer: string; checking: boolean; result: { verdict: Verdict; feedback: string } | null; error: unknown;
  }
  let quiz = $state<Quiz | null>(null);
  const question = $derived(quiz?.questions[quiz.step]);
  const count = $derived((quiz?.questions.length ?? chapter?.quiz?.length ?? 0) + 1);
  const VERDICTS = { got_it: 'Got it', partly: 'Partly', not_yet: 'Not yet' };

  /** The model tends to put the right answer in the same place. */
  function shuffle<T>(list: T[]): T[] {
    const out = [...list];
    for (let i = out.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [out[i], out[j]] = [out[j], out[i]];
    }
    return out;
  }
  function start() {
    debate = editing = null;
    const questions = chapter!.quiz!.map((q) => ({ ...q, options: shuffle(q.options) }));
    quiz = { questions, step: 0, right: 0, chosen: null, answer: '', checking: false, result: null, error: null };
  }
  function choose(i: number) {
    if (!quiz || !question || quiz.chosen !== null) return;
    const option = question.options[i];
    quiz.chosen = i;
    if (option.correct) quiz.right++;
    guard(assist.recordAnswer(at, question.question, option.text, option.correct ? 'got_it' : 'not_yet'));
  }
  async function check() {
    const q = quiz!;
    q.checking = true;
    q.error = null;
    try {
      q.result = await assist.grade(at, q.answer.trim());
      if (q.result.verdict === 'got_it') q.right++;
    } catch (e) {
      q.error = e;
    }
    q.checking = false;
  }
  function advance() {
    quiz!.step++;
    quiz!.chosen = null;
  }
</script>

{#snippet you()}<span class="you">You</span>{/snippet}

{#snippet pointRow(p: Point, number: number)}
  <li>
    <span class="n mute">{number || ''}</span>
    <div class="point">
      {#if editing?.id === p.id}
        <textarea {@attach takeFocus} aria-label="Edit this point" bind:value={editing.text} onkeydown={(e) => {
          e.stopPropagation();
          if (e.key === 'Escape') editing = null;
          if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); guard(saveEdit()); }
        }}></textarea>
        <div class="row">
          <button class="btn primary" onclick={() => guard(saveEdit())}>Save</button>
          <button class="btn" onclick={() => (editing = null)}>Cancel</button>
          <button class="btn mute" onclick={() => { editing!.text = ''; guard(saveEdit()); }}>Remove this point</button>
        </div>
      {:else if p.basis === 'reader_view'}<p class="view">{@render you()} {p.text}</p>
      {:else}<p class="claim">{p.text}</p>{/if}
      {#if debate?.id === p.id}
        <div class="debate" bind:this={talkBox}>
          {#each debate.said as s, i (i)}<p class={s.who === 'reader' ? 'said' : ''}>{s.text}</p>{/each}
          {#if debate.busy}<p class="wait" role="status"><Panda size={30} mood="thinking" />cho is thinking</p>{/if}
          {#each debate.edits as e, i (i)}
            <div class="offer">
              {#if e.op === 'add'}<small class="mute">Add below it</small><p>{#if e.basis === 'reader_view'}{@render you()} {/if}{e.claim}</p>
              {:else if e.op === 'remove'}<small class="mute">Remove</small><p><s>{claim(e.id)}</s></p>
              {:else}<small class="mute">Change to</small><p>{e.claim}</p>{/if}
            </div>
          {/each}
          {#if debate.error}<Problem error={debate.error} />{/if}
          {#if debate.edits.length}
            <div class="row">
              <button class="btn primary" onclick={() => guard(accept())}>Accept</button>
              <button class="btn" onclick={() => (debate = null)}>Leave as it is</button>
            </div>
          {/if}
          <Ask bind:value={debate.text} placeholder={debate.said.length ? 'Answer cho' : 'Why do you disagree?'} focus busy={debate.busy} send={argue} leave={() => (debate = null)} />
        </div>
      {/if}
    </div>
    <div class="tools">
      {#if p.at}<button class="btn mute" onclick={() => show(p.at!)}>In the book</button>{/if}
      <button class="btn mute" onclick={() => (editing = { id: p.id, text: p.text })}>Edit</button>
      <button class="btn mute" aria-expanded={debate?.id === p.id} onclick={() => disagree(p.id)}>Disagree</button>
    </div>
  </li>
{/snippet}

<div class="end">
  <div class="bar" data-tauri-drag-region>
    <button class="btn" onclick={back}><Icon name="left" />Back to the page</button>
    <span class="space" data-tauri-drag-region></span>
    {#if next}<button class="btn outline next" onclick={next.go}><span>Next chapter: {next.title}</span><Icon name="right" /></button>{/if}
  </div>
  <div class="columns">
    {#if error}<div class="notice"><Problem {error} retry={() => { error = null; guard(load()); }} /></div>{/if}
    {#if chapter?.status === 'preparing'}
      <div class="notice">
        <h1>{chapter.title}</h1>
        <p class="wait" role="status"><Panda size={30} mood="thinking" />cho is still preparing the main points and a quiz. This takes about half a minute, and you can read on.</p>
      </div>
    {:else if chapter?.status === 'none'}
      <div class="notice">
        <h1>{chapter.title}</h1>
        {#if chapter.error}<Problem error={chapter.error} />{/if}
        <p class="mute">The main points and the quiz of this chapter are not prepared yet. They cover the whole chapter, so they can tell you what comes next in it.</p>
        <button class="btn primary" onclick={() => guard(prepare())}>Prepare now</button>
      </div>
    {:else if chapter?.points}
      {#if !quiz}
        <section class="points">
          <h1>Main points of {chapter.title}</h1>
          <ol>
            {#each chapter.points as p, i (p.id)}
              {@render pointRow(p, p.basis === 'reader_view' ? 0 : chapter.points.slice(0, i + 1).filter((q) => q.basis !== 'reader_view').length)}
            {/each}
          </ol>
          {#if chapter.canUndo}<button class="btn mute" onclick={async () => { chapter = await assist.undo(at); }}><Icon name="back" />Undo the last change</button>{/if}
        </section>
      {/if}
      <section class={['side', quiz && 'alone']}>
        {#if !quiz}
          {#if chapter.thoughts?.length}
            <h2>What do you think?</h2>
            <div class="thoughts">
              {#each asked as t (t.question)}
                <Thought thought={t} {part} {talk} {page} {show} {chat} answered={() => answered.add(t.question)} another={unanswered.length > 1 ? () => turn++ : undefined} />
              {/each}
            </div>
          {:else if !chapter.thoughts}
            <h2>What do you think?</h2>
            {#if asking}<p class="wait" role="status"><Panda size={30} mood="thinking" />cho is looking for a good question</p>
            {:else}
              {#if askError}<Problem error={askError} />{/if}
              <p class="mute">cho can ask what you think about details of this chapter.</p>
              <button class="btn outline big" onclick={askMe}>Ask me</button>
            {/if}
          {/if}
          {#if chapter.quiz?.length}
            <h2>Test yourself</h2>
            <p class="mute">{chapter.quiz.length} choices and one answer in your own words. The main points hide while you answer.</p>
            <button class="btn primary big" onclick={start}>Start the quiz</button>
          {/if}
          {#if marked.length}
            <h2>You marked in this chapter</h2>
            {#each marked as h (h.id)}<p class="mark"><span class={h.color === BARE ? 'commented' : 'marked'}>{h.text}</span></p>{/each}
          {/if}
        {:else if question}
          <span class="mute">Question {quiz.step + 1} of {count}</span>
          <h2 class="question">{question.question}</h2>
          {#each question.options as o, i (o.text)}
            {const open = $derived(quiz.chosen !== null)}
            <button class={['btn option', open && o.correct && 'right', quiz.chosen === i && 'chosen']} aria-disabled={open} onclick={() => choose(i)}>
              <span>{o.text}{#if open && (o.correct || quiz.chosen === i)}<small>{o.why}</small>{/if}</span>
              {#if open && o.correct}<b>Right</b>{:else if quiz.chosen === i}<b>Not this one</b>{/if}
            </button>
          {/each}
          {#if quiz.chosen !== null}
            <div class="row">
              <button class="btn primary" onclick={advance}>Next question</button>
              <button class="btn outline" onclick={() => show(question.at)}>Show the passage</button>
            </div>
          {/if}
        {:else if quiz.step < count}
          <span class="mute">Question {count} of {count}, in your own words</span>
          <h2 class="question">{chapter.open?.question}</h2>
          <textarea rows="4" aria-label="Your answer" placeholder="One or two sentences are enough, in any language" readonly={quiz.checking || !!quiz.result} bind:value={quiz.answer} onkeydown={(e) => e.stopPropagation()}></textarea>
          {#if quiz.checking}<p class="wait" role="status"><Panda size={30} mood="thinking" />cho is reading your answer</p>
          {:else if quiz.result}
            <div class="debate"><b>{VERDICTS[quiz.result.verdict]}</b><p>{quiz.result.feedback}</p></div>
            <div class="row">
              <button class="btn primary" onclick={advance}>Finish</button>
              {#if chapter.open?.at}<button class="btn outline" onclick={() => show(chapter!.open!.at!)}>Show the passage</button>{/if}
            </div>
          {:else}
            {#if quiz.error}<Problem error={quiz.error} />{/if}
            <div class="row">
              <button class="btn primary" disabled={!quiz.answer.trim()} onclick={check}>Check my answer</button>
              <button class="btn" onclick={advance}>Skip</button>
            </div>
          {/if}
        {:else}
          <h2>{quiz.right} of {count}</h2>
          <p class="mute">{quiz.right === count ? 'You have this chapter.' : 'The main points are a good way to see what slipped.'}</p>
          <div class="row">
            <button class="btn primary" onclick={() => (quiz = null)}>Back to the main points</button>
            <button class="btn outline" onclick={start}>Take it again</button>
          </div>
        {/if}
      </section>
    {/if}
  </div>
</div>

<style>
  .end { position: fixed; inset: 0; z-index: 12; background: var(--page); display: flex; flex-direction: column; }
  .next { max-width: 50%; }
  .next span { overflow: hidden; text-overflow: ellipsis; }
  .columns { flex: 1; min-height: 0; overflow: auto; display: flex; gap: 64px; padding: 36px clamp(24px, 7vw, 96px) 48px; justify-content: center; align-items: flex-start; }
  h1 { font: 500 34px/42px var(--book-font); letter-spacing: -0.01em; margin: 0; text-wrap: balance; }
  h2 { font: 600 20px/28px var(--ui-font); }
  .notice { max-width: 640px; display: flex; flex-direction: column; align-items: flex-start; gap: 20px; font-size: 16px; line-height: 25px; }
  .points { flex: 1; min-width: 0; max-width: 780px; display: flex; flex-direction: column; align-items: flex-start; gap: 24px; }
  ol { list-style: none; margin: 0; padding: 0; width: 100%; }
  li { display: flex; gap: 16px; padding: 16px 0; border-top: 1px solid var(--line); }
  .n { width: 16px; font: 500 19px/29px var(--book-font); }
  .point { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 12px; }
  .claim { font: 400 19px/29px var(--book-font); }
  .claim, .view, .debate p { user-select: text; -webkit-user-select: text; }
  .view { font-size: 16px; line-height: 27px; }
  .you { background: var(--mark); color: var(--mark-ink); padding: 2px 6px; border-radius: 3px; font-weight: 500; margin-right: 4px; }
  .tools { display: flex; align-items: flex-start; }
  .tools .btn { font-weight: 400; padding: 0 9px; }
  .row { display: flex; flex-wrap: wrap; gap: 8px; }
  textarea { width: 100%; resize: none; field-sizing: content; min-height: 60px; padding: 10px 12px; background: var(--card); border: 1px solid var(--line-strong); border-radius: 8px; user-select: text; -webkit-user-select: text; }
  .point > textarea { font: 400 19px/29px var(--book-font); }
  .debate { scroll-margin: 16px; display: flex; flex-direction: column; gap: 12px; padding: 14px 16px; border-radius: 12px; background: var(--tint); }
  .debate :global(.field) { background: var(--card); }
  .said { font-weight: 500; }
  .offer { padding: 10px 12px; border-radius: 8px; background: var(--card); }
  .offer small { font-size: 13px; }
  .wait { display: flex; align-items: center; gap: 12px; }
  .side { width: 380px; flex: none; display: flex; flex-direction: column; align-items: stretch; gap: 12px; padding-top: 6px; }
  .side > .big { align-self: flex-start; min-height: 44px; padding: 0 18px; }
  .side.alone { width: min(640px, 100%); padding-top: 4vh; }
  .side.alone textarea { min-height: 120px; font-size: 16px; line-height: 25px; }
  .side > :global(* + h2) { margin-top: 28px; }
  .thoughts { display: flex; flex-direction: column; gap: 24px; }
  .mark { font: 400 17px/28px var(--book-font); }
  .side > .question { margin-top: 0; font: 500 22px/31px var(--book-font); margin-bottom: 6px; }
  .option { white-space: normal; text-align: left; justify-content: space-between; gap: 16px; padding: 12px 14px; font: 400 15px/22px var(--ui-font); box-shadow: inset 0 0 0 1px var(--line-strong); }
  .option[aria-disabled='true']:hover { background: none; }
  .option small { display: block; margin-top: 6px; font-size: 14px; line-height: 21px; color: var(--mute); }
  .option b { flex: none; font-weight: 600; }
  .option.right, .option.right[aria-disabled='true']:hover { background: var(--tint); box-shadow: inset 0 0 0 2px var(--blue); }
  .option.chosen:not(.right) { box-shadow: inset 0 0 0 2px var(--line-strong); }
  @media (max-width: 1080px) {
    .columns { flex-direction: column; justify-content: flex-start; align-items: stretch; gap: 40px; }
    .points { flex: none; }
    .side { width: 100%; max-width: 640px; }
  }
  @media (max-width: 760px) { li { flex-wrap: wrap; } .point { flex-basis: calc(100% - 40px); } .tools { margin-left: 32px; } }
</style>
