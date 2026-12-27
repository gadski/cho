<script lang="ts">
  import type { Message, Quote } from './lib/assist';
  import type { Conversation } from './lib/conversation.svelte';
  import Panda from './Panda.svelte';
  import Prose from './Prose.svelte';

  let { talk, messages, owner, tell, show, quotes = true }: {
    talk: Conversation; messages: Message[]; owner: string;
    tell: (m: Message) => void; show?: (q: Quote) => void;
    /** Off in a margin card, which already stands beside its passage. */
    quotes?: boolean;
  } = $props();

  const pending = $derived(talk.pending?.owner === owner ? talk.pending : null);
</script>

{#snippet question(text: string, quote: Quote | null)}
  <div class="reader">
    {#if quote && quotes}<button class="quote" onclick={() => show?.(quote)}>{quote.text}</button>{/if}
    <p>{text}</p>
  </div>
{/snippet}

{#each messages as m (m.id)}
  {#if m.who === 'reader'}
    {@render question(m.text, m.quote)}
  {:else}
    <div class="cho">
      {#if m.spoiler}<span class="ahead">{m.spoiler}</span>{/if}
      <Prose text={m.text} />
      {#if m.later !== null}<button class="btn outline" disabled={!!talk.pending} onclick={() => tell(m)}>Tell me anyway</button>{/if}
    </div>
  {/if}
{/each}
{#if pending}
  {#if pending.question !== null}{@render question(pending.question, pending.quote)}{/if}
  {#each pending.answers as text, i (i)}
    {#if text}<div class="cho"><Prose {text} /></div>
    {:else}<div class="wait" role="status"><Panda size={30} mood="thinking" />cho is thinking</div>{/if}
  {/each}
{/if}

<style>
  .reader { align-self: flex-end; max-width: 88%; padding: 9px 14px; border-radius: 12px; background: var(--tint); display: flex; flex-direction: column; gap: 6px; }
  .reader p { white-space: pre-line; overflow-wrap: anywhere; user-select: text; -webkit-user-select: text; }
  .quote {
    border: 0; background: none; padding: 0; text-align: left; font: 400 14px/21px var(--book-font); color: var(--mute);
    display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden;
  }
  .quote:hover { color: var(--ink); }
  .cho { display: flex; flex-direction: column; align-items: flex-start; gap: 8px; }
  .ahead { font: 600 13px/18px var(--ui-font); padding: 4px 8px; border-radius: 6px; box-shadow: inset 0 0 0 1px var(--line-strong); }
  .wait { display: flex; align-items: center; gap: 12px; color: var(--mute); }
</style>
