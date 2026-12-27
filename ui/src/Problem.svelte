<script lang="ts">
  import { openUrl } from './lib/api';
  import { explainProblem, needsSetup, SETUP_URL } from './lib/assist';

  let { error, retry }: { error: unknown; retry?: () => void } = $props();
</script>

<div role="alert">
  <p>{explainProblem(error)}</p>
  <div>
    {#if retry}<button class="btn outline" onclick={retry}>Try again</button>{/if}
    {#if needsSetup(error)}<button class="btn" onclick={() => openUrl(SETUP_URL)}>How to install it</button>{/if}
  </div>
</div>

<style>
  div { display: flex; flex-direction: column; gap: 8px; }
  div > div { flex-direction: row; }
</style>
