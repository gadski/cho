<script lang="ts">
  import { onMount } from 'svelte';
  import { assist, type Settings, type Status } from './lib/assist';
  import Problem from './Problem.svelte';

  let { settings, change, clear }: { settings: Settings; change: (c: Partial<Settings>) => void; clear: () => void } = $props();

  const LANGUAGES = ['Russian', 'English', 'Ukrainian', 'German', 'French', 'Spanish', 'Italian', 'Portuguese', 'Polish', 'Chinese', 'Japanese'];
  const MODELS = [['claude-opus-5-6', 'Best answers', 'Opus 5.6'], ['claude-sonnet-5-6', 'Lighter', 'Sonnet 5.6, about half the usage']] as const;

  let status = $state.raw<Status | null>(null);
  let checking = $state(false);
  async function check(fresh: boolean) {
    checking = true;
    status = await assist.status(fresh).catch(() => null);
    checking = false;
  }
  onMount(() => void check(true));
  const percent = (w?: { utilization: number }) => `${Math.round((w?.utilization ?? 0) * 100)}%`;
</script>

{#snippet language(key: 'translateTo' | 'explainIn', label: string)}
  <label class="row">{label}
    <select value={settings[key]} onchange={(e) => change({ [key]: e.currentTarget.value })}>
      {#if key === 'explainIn'}<option value="the language of the book">The book's language</option>{/if}
      {#each LANGUAGES as l (l)}<option>{l}</option>{/each}
    </select>
  </label>
{/snippet}

<div class="settings">
  <section>
    <h3>Connection</h3>
    {#if status?.error}<Problem error={status.error} retry={() => void check(true)} />
    {:else if checking}<p class="mute">Checking Claude Code…</p>
    {:else if status}<p>Connected through Claude Code on this Mac.</p>{/if}
    {#if status?.limits?.five_hour}
      <p class="mute">Your Claude plan: {percent(status.limits.five_hour)} of the 5-hour limit used, {percent(status.limits.seven_day)} of the week.</p>
    {/if}
  </section>
  <section>
    <h3>Model</h3>
    {#each MODELS as [id, name, about] (id)}
      <button class="btn choice" aria-pressed={settings.model === id} onclick={() => change({ model: id })}><span>{name}</span><small class="mute">{about}</small></button>
    {/each}
  </section>
  <section>
    <h3>Languages</h3>
    {@render language('translateTo', 'Translate into')}
    {@render language('explainIn', 'Explain in')}
  </section>
  <section>
    <h3>While you read</h3>
    <label class="row">Comments from the panda
      <input type="checkbox" checked={settings.charm} onchange={(e) => change({ charm: e.currentTarget.checked })} /></label>
    <label class="row">Prepare main points and a quiz early in each chapter
      <input type="checkbox" checked={settings.prepare} onchange={(e) => change({ prepare: e.currentTarget.checked })} /></label>
  </section>
  <section>
    <h3>This conversation</h3>
    <p class="mute">What you ask about, and the text you have read, goes to Claude. Claude Code keeps a copy of the conversation on this Mac until you start a new one or remove the book.</p>
    <button class="btn outline" onclick={clear}>Start a new conversation</button>
  </section>
</div>

<style>
  .settings { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 26px; font-size: 14px; line-height: 21px; padding: 2px; }
  section { display: flex; flex-direction: column; align-items: stretch; gap: 8px; }
  section > .outline { align-self: flex-start; }
  h3 { margin: 0; font: 600 14px/20px var(--ui-font); }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 16px; min-height: 32px; }
  input { width: 18px; height: 18px; accent-color: var(--blue); flex: none; }
  select { font: inherit; color: inherit; background: var(--card); border: 1px solid var(--line-strong); border-radius: 8px; padding: 6px 8px; }
  .choice { justify-content: space-between; min-height: 42px; box-shadow: inset 0 0 0 1px var(--line); }
  .choice small { font-weight: 400; font-size: 13px; }
  .choice[aria-pressed='true'] { box-shadow: inset 0 0 0 2px var(--blue); }
</style>
