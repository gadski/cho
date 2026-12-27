<script lang="ts" module>
  export type CheckState = 'none' | 'offer' | 'waiting' | 'working' | 'failed';
</script>

<script lang="ts">
  // Offers to have Claude look at the pages of a PDF that the quick reading was unsure about.
  import { onMount } from 'svelte';
  import { api } from './lib/api';
  import { assist, newJob } from './lib/assist';
  import Problem from './Problem.svelte';

  let { id, stage = $bindable('none'), progress = $bindable(''), repaired }: {
    id: string; stage?: CheckState;
    /** For the foot of the page while Claude works. */
    progress?: string;
    /** Called when repaired pages wait to be shown. */
    repaired: (count: number) => Promise<void>;
  } = $props();

  let pages = $state.raw<number[]>([]);
  let total = $state(1);
  let error = $state.raw<unknown>(null);
  let gone = false;
  let job = '';
  const setting = $derived(`check:${id}`);
  const share = $derived((pages.length / total) * 100);

  onMount(() => {
    void (async () => {
      ({ pages, total } = await api.pdfDoubts(id));
      if (!pages.length || gone) return;
      const answer = await api.setting<'yes' | 'no'>(setting);
      if (answer === 'yes') return run();
      stage = answer === 'no' || (await assist.status()).error ? 'waiting' : 'offer';
    })().catch(console.error);
    return () => {
      gone = true;
      if (job) void assist.stop(job).catch(console.error);
    };
  });

  async function answer(yes: boolean) {
    if (!yes) stage = 'waiting';
    void api.setSetting(setting, yes ? 'yes' : 'no').catch(console.error);
    if (yes) await run();
  }

  async function run() {
    stage = 'working';
    error = null;
    const todo = pages;
    let count = 0;
    try {
      const { sketchPages } = await import('./lib/pdf-view');
      const sketches = await sketchPages(id, [...new Set(todo.flatMap((p) => [p - 1, p, p + 1]))].filter((p) => p >= 0 && p < total));
      for (const [i, page] of todo.entries()) {
        if (gone) return;
        progress = todo.length === 1 ? `Claude is checking page ${page + 1}` : `Claude is checking pages, ${i + 1} of ${todo.length}`;
        job = newJob();
        const near = Object.fromEntries([page - 1, page, page + 1].filter((p) => p in sketches).map((p) => [p, sketches[p]]));
        if ((await assist.checkPage(id, page, near, job)) === 'repaired') count++;
        pages = pages.filter((p) => p !== page);
      }
      stage = 'none';
    } catch (e) {
      if (gone) return;
      error = e;
      stage = 'failed';
    } finally {
      job = progress = '';
    }
    if (count && !gone) await repaired(count);
  }
</script>

{#if stage === 'offer' || stage === 'failed'}
  <div class="card check" role="group" aria-label="Check this PDF with Claude">
    {#if stage === 'failed'}
      <Problem {error} retry={() => void run()} />
      <button class="btn mute" onclick={() => (stage = 'waiting')}>Later</button>
    {:else}
      <p>
        {pages.length === 1 ? `Page ${pages[0] + 1} of this PDF` : `${pages.length} of the ${total} pages in this PDF`}
        may look wrong{pages.length > 1 ? ` (${share < 1 ? 'under 1' : Math.round(share)}% of the book)` : ''}. Tables are the usual reason.
      </p>
      <p class="mute">Claude can check {pages.length === 1 ? 'it' : 'them'} while you read. It gets the text of {pages.length === 1 ? 'that page' : 'those pages'} and what is next to {pages.length === 1 ? 'it' : 'them'}, and it cannot change the author's words.</p>
      <div>
        <button class="btn primary" onclick={() => void answer(true)}>{pages.length === 1 ? 'Check the page' : 'Check the pages'}</button>
        <button class="btn" onclick={() => void answer(false)}>Not now</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .check { position: fixed; left: 24px; bottom: 76px; z-index: 6; width: 340px; max-width: calc(100vw - 48px); padding: 16px; display: flex; flex-direction: column; gap: 10px; font-size: 14px; line-height: 20px; }
  .check p { margin: 0; }
  .check .mute { font-size: 13px; line-height: 18px; }
  .check > div:last-child { display: flex; gap: 8px; }
</style>
