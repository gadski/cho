<script lang="ts">
  import Icon from './Icon.svelte';
  import { takeFocus } from './lib/focus';

  let { value = $bindable(''), placeholder, label = placeholder, focus = false, busy = false, send, stop, leave }: {
    value?: string; placeholder: string; label?: string; focus?: boolean;
    /** While an answer is written the button stops it. */
    busy?: boolean;
    send: () => void; stop?: () => void; leave: () => void;
  } = $props();
</script>

<div class="field ask">
  <textarea rows="1" aria-label={label} {placeholder} {@attach focus && takeFocus} bind:value
    onkeydown={(e) => {
      e.stopPropagation();
      if (e.key === 'Escape') leave();
      // Enter also confirms a word in Japanese or Chinese input, which must not send.
      if (e.key !== 'Enter' || e.shiftKey || e.isComposing) return;
      e.preventDefault();
      if (value.trim() && !busy) send();
    }}></textarea>
  {#if busy && stop}
    <button class="btn icon outline" aria-label="Stop" title="Stop" onclick={stop}><i></i></button>
  {:else}
    <button class="btn icon primary" aria-label="Send" disabled={busy || !value.trim()} onclick={() => send()}><Icon name="send" /></button>
  {/if}
</div>

<style>
  .ask { padding: 4px 4px 4px 12px; gap: 6px; align-items: flex-end; }
  textarea { flex: 1; min-width: 0; resize: none; field-sizing: content; max-height: 160px; padding: 7px 0; font-size: 15px; line-height: 22px; background: none; border: 0; outline: 0; }
  i { width: 11px; height: 11px; border-radius: 2px; background: var(--ink); }
</style>
