<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { Message, Page, Quote, Settings } from './lib/assist';
  import type { Conversation } from './lib/conversation.svelte';
  import Ask from './Ask.svelte';
  import AssistSettings from './AssistSettings.svelte';
  import Icon from './Icon.svelte';
  import Messages from './Messages.svelte';
  import Panda from './Panda.svelte';
  import Problem from './Problem.svelte';

  let { talk, page, settings, quote = $bindable(), options = $bindable(), change, close, show, markRead }: {
    talk: Conversation; page: Page; settings: Settings;
    /** The passage that the next question is about. */
    quote: Quote | null;
    options: boolean;
    change: (c: Partial<Settings>) => Promise<unknown>; close: () => void;
    show: (q: Quote) => void; markRead: () => Promise<unknown>;
  } = $props();

  let text = $state('');
  let error = $state.raw<unknown>(null);
  let retry = $state.raw<(() => void) | undefined>();
  let list = $state<HTMLElement>();

  // The line on what cho knows changes with the page.
  $effect(() => {
    const at = page;
    const timer = setTimeout(() => talk.load(at).catch((e) => (error = e)), 300);
    return () => clearTimeout(timer);
  });

  // Keep the newest text in view, unless the reader scrolled up.
  let follow = true;
  $effect(() => {
    void [talk.messages, talk.pending?.answers.join(), error];
    if (follow) void tick().then(() => list?.scrollTo({ top: list.scrollHeight }));
  });

  async function send() {
    const question = { text: text.trim(), quote };
    text = '';
    quote = null;
    error = null;
    follow = true;
    try {
      await talk.ask('chat', page, question);
    } catch (e) {
      error = e;
      text = question.text;
      quote = question.quote;
      retry = () => void send();
    }
  }

  async function tell(m: Message) {
    error = null;
    try {
      await talk.tell('chat', page, m);
    } catch (e) {
      error = e;
      retry = () => void tell(m);
    }
  }

  onMount(() => () => (quote = null));
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (options = false)} />

<aside class="chat" aria-label="Discuss the book">
  <header>
    <Panda size={28} mood={talk.thinking() ? 'thinking' : 'comment'} />
    <b>{options ? 'Settings for cho' : 'Discuss the book'}</b>
    <button class={['btn icon', options && 'on']} aria-label="Settings for cho" aria-pressed={options} onclick={() => (options = !options)}><Icon name="sliders" /></button>
    <button class="btn icon" aria-label="Close" onclick={close}><Icon name="close" /></button>
  </header>
  {#if options}
    <AssistSettings {settings} {change} clear={() => { options = false; error = null; void talk.clear(page).catch((e) => (error = e)); }} />
  {:else}
    <div class="scope">
      <span>{talk.ahead ? 'cho may look ahead, so answers can hold spoilers' : talk.knows}</span>
      <button class="btn" onclick={() => (talk.ahead = !talk.ahead)}>{talk.ahead ? 'No spoilers' : 'Look ahead'}</button>
    </div>
    {#if talk.gaps && !talk.ahead}
      <button class="btn gaps" onclick={() => void markRead().then(() => talk.load(page)).catch((e) => (error = e))}>I have read everything up to here</button>
    {/if}
    <div class="list" bind:this={list} onscroll={() => (follow = list!.scrollHeight - list!.scrollTop - list!.clientHeight < 60)}>
      {#if !talk.messages.length && !talk.pending}
        <p class="mute">Ask about an idea, disagree with the author, or test whether you got the point. cho answers from what you have read.</p>
      {/if}
      <Messages {talk} messages={talk.messages} owner="chat" {tell} {show} />
      {#if error}<Problem {error} {retry} />{/if}
    </div>
    {#if quote}
      <div class="attached">
        <p>{quote.text}</p>
        <button class="btn icon" aria-label="Remove the passage" onclick={() => (quote = null)}><Icon name="close" size={14} /></button>
      </div>
    {/if}
    {#key quote}
      <Ask bind:value={text} placeholder={quote ? 'Ask about this passage' : 'Ask about anything you have read'} focus busy={!!talk.pending} {send} stop={() => talk.stop()} leave={close} />
    {/key}
  {/if}
</aside>

<style>
  .chat { position: fixed; z-index: 8; right: 0; top: 0; bottom: 0; width: 392px; max-width: 100vw; padding: 12px 20px 20px; border-left: 1px solid var(--line); background: var(--card); display: flex; flex-direction: column; gap: 14px; }
  header { display: flex; align-items: center; gap: 4px; }
  header b { flex: 1; padding-left: 10px; font: 600 16px/24px var(--ui-font); }
  .scope { display: flex; align-items: center; gap: 8px; padding: 6px 6px 6px 12px; border-radius: 8px; background: var(--tint); font-size: 14px; line-height: 20px; }
  .scope span { flex: 1; }
  .gaps { align-self: flex-start; margin: -8px 0 0; font-weight: 400; color: var(--mute); }
  .list { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 18px; margin-right: -12px; padding-right: 12px; }
  .attached { display: flex; align-items: flex-start; gap: 4px; margin-bottom: -6px; }
  .attached p { flex: 1; padding: 6px 0 0 2px; font: 400 14px/21px var(--book-font); color: var(--mute); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
</style>
