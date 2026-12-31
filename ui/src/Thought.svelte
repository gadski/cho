<script lang="ts">
  // A question of cho about what the reader thinks, their answer, and what cho says to it.
  import type { Page, Range, Thought } from './lib/assist';
  import type { Conversation } from './lib/conversation.svelte';
  import Ask from './Ask.svelte';
  import Panda from './Panda.svelte';
  import Problem from './Problem.svelte';
  import Prose from './Prose.svelte';

  let { thought, part, talk, page, show, chat, answered, another }: {
    thought: Thought; part: number; talk: Conversation; page: () => Page;
    show: (at: Range) => void; chat: () => void; answered: () => void;
    /** Asks a different question, if there is one. */
    another?: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  const { question, at } = thought;
  const key = `thought:${question}`;
  // svelte-ignore state_referenced_locally
  let said = $state(thought.answer);
  // svelte-ignore state_referenced_locally
  let reply = $state(thought.reply);
  let text = $state('');
  let changing = $state(false);
  let error = $state.raw<unknown>(null);
  const mine = $derived(talk.pending?.owner === key ? talk.pending : null);

  async function send(answer = text.trim()) {
    text = '';
    said = answer;
    reply = error = null;
    changing = false;
    answered();
    try {
      const quote = at && { section: at[0], start: at[1], end: at[2], text: '' };
      const added = await talk.ask(key, page(), { text: answer, quote, about: question, thought: part });
      reply = added.slice(1).find((m) => m.who === 'cho' && m.spoiler === null)?.text ?? null;
    } catch (e) {
      error = e;
    }
  }
  function change() {
    text = said!;
    changing = true;
  }
</script>

<div class="thought">
  <p class="question">{question}</p>
  {#if said === null || changing}
    <Ask bind:value={text} label="Your answer to: {question}" placeholder="What do you think?" focus={changing} busy={!!talk.pending} {send} leave={() => (changing = false)} />
    {#if !changing}
      <div class="row">
        {#if at}<button class="btn mute" onclick={() => show(at)}>Show the passage</button>{/if}
        {#if another}<button class="btn mute" onclick={another}>Another question</button>{/if}
      </div>
    {/if}
  {:else}
    <p class="said">{said}</p>
    {#if mine && !mine.answers[0]}<p class="wait" role="status"><Panda size={30} mood="thinking" />cho is thinking</p>
    {:else if mine || reply}<div class="reply" aria-live="polite"><Prose text={mine?.answers[0] ?? reply!} /></div>
    {:else if error}<Problem {error} retry={() => void send(said!)} />{/if}
    {#if !mine}
      <div class="row">
        {#if reply}<button class="btn mute" onclick={chat}>Continue in the chat</button>{/if}
        <button class="btn mute" onclick={change}>Change my answer</button>
      </div>
    {/if}
  {/if}
</div>

<style>
  .thought { display: flex; flex-direction: column; align-items: stretch; gap: 10px; }
  .question { font: 400 17px/26px var(--book-font); }
  .said { white-space: pre-line; overflow-wrap: anywhere; padding: 9px 14px; border-radius: 12px; background: var(--tint); user-select: text; -webkit-user-select: text; }
  .wait { display: flex; align-items: center; gap: 12px; color: var(--mute); }
  .row { display: flex; flex-wrap: wrap; }
  .btn { font-weight: 400; }
  .row { margin: -4px 0 0 -12px; }
</style>
