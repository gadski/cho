<script lang="ts">
  import { getContext, onMount, setContext } from 'svelte';
  import { openUrl } from './lib/api';
  import { assist, KEYS_URL, MEMORY_ABOUT, type Provider, type Settings, type Status } from './lib/assist';
  import Problem from './Problem.svelte';

  let { settings, change, clear }: { settings: Settings; change: (c: Partial<Settings>) => Promise<unknown>; clear: () => void } = $props();

  const LANGUAGES = ['Russian', 'English', 'Ukrainian', 'German', 'French', 'Spanish', 'Italian', 'Portuguese', 'Polish', 'Chinese', 'Japanese'];
  const MODELS = [['claude-opus-5-6', 'Best answers', 'Opus 5.6'], ['claude-sonnet-5-6', 'Lighter', 'Sonnet 5.6, about half the cost']] as const;

  const memories = getContext<(() => void) | undefined>('memories');

  let status = $state.raw<Status | null>(null);
  let checking = $state(false);
  let checks = 0;
  async function check(fresh: boolean) {
    const mine = ++checks;
    checking = true;
    const found = await assist.status(fresh).catch(() => null);
    // The reader may have switched in the meantime.
    if (mine !== checks) return;
    status = found;
    checking = false;
  }

  // The settings are open already, so a problem need not offer them.
  setContext('connect', undefined);
  const WAYS: [Provider, string, string][] = [['claude_code', 'Claude Code', 'Uses your Claude plan'], ['api', 'API key', 'Pay for what you use']];
  let key = $state('');
  let keyError = $state.raw<unknown>(null);
  let saving = $state(false);

  async function choose(provider: Provider) {
    if (provider === settings.provider) return;
    status = keyError = null;
    key = '';
    checking = true;
    await change({ provider });
    await check(true);
  }

  async function saveKey(e: SubmitEvent) {
    e.preventDefault();
    if (!key.trim() || saving) return;
    saving = true;
    keyError = null;
    try {
      await assist.setKey(key);
      key = '';
      await check(false);
    } catch (problem) {
      keyError = problem;
    }
    saving = false;
  }

  async function removeKey() {
    keyError = null;
    await assist.deleteKey().catch((problem) => (keyError = problem));
    await check(false);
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
    {#each WAYS as [id, name, about] (id)}
      <button class="btn choice" aria-pressed={settings.provider === id} onclick={() => void choose(id)}><span>{name}</span><small class="mute">{about}</small></button>
    {/each}
    {#if settings.provider === 'api' && status && !status.keyEnd && status.error?.kind === 'no_key'}
      <form onsubmit={saveKey}>
        <label for="api-key">Your API key</label>
        <div class="key">
          <input id="api-key" type="password" autocomplete="off" spellcheck="false" placeholder="sk-ant-…" bind:value={key} />
          <button class="btn primary" disabled={!key.trim() || saving}>{saving ? 'Checking' : 'Save'}</button>
        </div>
        {#if keyError}<Problem error={keyError} />{/if}
      </form>
      <p class="mute">cho keeps the key in the Keychain of this Mac and sends it only to Anthropic, who bill each answer to the account it belongs to. A Claude plan is separate.</p>
      <button class="btn outline" onclick={() => openUrl(KEYS_URL)}>Get a key</button>
    {:else if status?.error}<Problem error={status.error} retry={() => void check(true)} />
    {:else if checking}<p class="mute" role="status">Checking the connection</p>
    {:else if status}<p>{settings.provider === 'api' ? 'Connected with your API key.' : 'Connected through Claude Code on this Mac.'}</p>{/if}
    {#if settings.provider === 'api' && status?.keyEnd}
      {#if keyError}<Problem error={keyError} />{/if}
      <div class="row"><span class="mute">Key ending in {status.keyEnd}</span><button class="btn outline" onclick={() => void removeKey()}>Remove key</button></div>
    {/if}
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
    <label class="row">Comments and questions from the panda
      <input type="checkbox" checked={settings.charm} onchange={(e) => change({ charm: e.currentTarget.checked })} /></label>
    <label class="row">Prepare main points and a quiz early in each chapter
      <input type="checkbox" checked={settings.prepare} onchange={(e) => change({ prepare: e.currentTarget.checked })} /></label>
  </section>
  <section>
    <h3>Memory</h3>
    <label class="row">Remember me across books
      <input type="checkbox" checked={settings.memory} onchange={(e) => change({ memory: e.currentTarget.checked })} /></label>
    <p class="mute">{MEMORY_ABOUT}</p>
    {#if memories}<button class="btn outline" onclick={memories}>See what cho remembers</button>{/if}
  </section>
  <section>
    <h3>This conversation</h3>
    <p class="mute">What you ask about, and the text you have read, goes to Claude.
      {settings.provider === 'api' ? 'cho keeps the conversation on this Mac' : 'Claude Code keeps a copy of the conversation on this Mac'} until you start a new one or remove the book.</p>
    <button class="btn outline" onclick={clear}>Start a new conversation</button>
  </section>
</div>

<style>
  .settings { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 26px; font-size: 14px; line-height: 21px; margin: -4px; padding: 4px; }
  section { display: flex; flex-direction: column; align-items: stretch; gap: 8px; }
  section > .outline { align-self: flex-start; }
  h3 { margin: 0; font: 600 14px/20px var(--ui-font); }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 16px; min-height: 32px; }
  input[type='checkbox'] { width: 18px; height: 18px; accent-color: var(--blue); flex: none; }
  select { font: inherit; color: inherit; background: var(--card); border: 1px solid var(--line-strong); border-radius: 8px; padding: 6px 8px; }
  form { display: flex; flex-direction: column; gap: 6px; margin-top: 4px; }
  .key { display: flex; gap: 8px; }
  .key input { flex: 1; min-width: 0; height: 36px; padding: 0 10px; border: 1px solid var(--line-strong); border-radius: 8px; background: var(--card); }
  .choice { justify-content: space-between; min-height: 42px; box-shadow: inset 0 0 0 1px var(--line); }
  .choice small { font-weight: 400; font-size: 13px; }
  .choice[aria-pressed='true'] { box-shadow: inset 0 0 0 2px var(--blue); }
</style>
