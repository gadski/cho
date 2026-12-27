<script lang="ts">
  import { getContext } from 'svelte';
  import { openUrl } from './lib/api';
  import { CONSOLE_URL, explainProblem, needsConnection, needsCredit, needsSetup, SETUP_URL } from './lib/assist';

  let { error, retry }: { error: unknown; retry?: () => void } = $props();
  /** Opens the settings. Missing where they are already open. */
  const connect = getContext<(() => void) | undefined>('connect');
</script>

<div role="alert">
  <p>{explainProblem(error)}</p>
  <div>
    {#if connect && needsConnection(error)}<button class="btn primary" onclick={connect}>Connect Claude</button>{/if}
    {#if retry}<button class="btn outline" onclick={retry}>Try again</button>{/if}
    {#if needsSetup(error)}<button class="btn" onclick={() => openUrl(SETUP_URL)}>How to install it</button>{/if}
    {#if needsCredit(error)}<button class="btn" onclick={() => openUrl(CONSOLE_URL)}>Open the Console</button>{/if}
  </div>
</div>

<style>
  div { display: flex; flex-direction: column; gap: 8px; }
  div > div { flex-flow: row wrap; }
</style>
