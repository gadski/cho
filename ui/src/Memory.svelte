<script lang="ts">
  // What cho remembers about the reader, and the switch for it.
  import { assist, explainProblem, MEMORY_ABOUT, type Memories, type Memory } from './lib/assist';
  import { takeFocus } from './lib/focus';
  import { toast } from './lib/toast.svelte';

  let found = $state.raw<Memories | null>(null);
  let editing = $state<number | null>(null);
  let text = $state('');
  let confirming = $state(false);

  const groups = $derived(found ? [{ book: '', title: 'About you', memories: found.reader }, ...found.books].filter((g) => g.memories.length) : []);
  const failed = (e: unknown) => toast.show(explainProblem(e));

  $effect(() => {
    void assist.memories().then((m) => (found = m)).catch(failed);
  });

  async function change(memory: boolean) {
    await assist.settings({ memory });
    found = await assist.memories();
  }

  function edit(m: Memory) {
    editing = m.id;
    text = m.text;
  }

  async function save(m: Memory) {
    // Enter saves and then the field loses the focus, which must not save again.
    if (editing !== m.id) return;
    editing = null;
    if (text.trim() && text.trim() !== m.text) found = await assist.editMemory(m.id, text);
  }

  async function forgetAll() {
    confirming = false;
    found = await assist.clearMemories();
    toast.show('cho has forgotten everything it remembered');
  }
</script>

<main>
  {#if found}
    <section class="switch">
      <label>Remember me across books
        <input type="checkbox" checked={found.on} onchange={(e) => change(e.currentTarget.checked).catch(failed)} /></label>
      <p class="mute">{MEMORY_ABOUT}</p>
      {#if !found.on && groups.length}<p class="mute">Memory is off. cho keeps these but does not use them or add to them.</p>{/if}
    </section>
    {#each groups as group (group.book)}
      <section>
        <h2>{group.title}</h2>
        <ul>
          {#each group.memories as m (m.id)}
            <li>
              {#if editing === m.id}
                <textarea class="note" rows="1" aria-label="Memory" maxlength="400" bind:value={text} {@attach takeFocus} onblur={() => void save(m).catch(failed)}
                  onkeydown={(e) => {
                    if (e.key === 'Escape') editing = null;
                    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); void save(m).catch(failed); }
                  }}></textarea>
              {:else}
                <p>{m.text}</p>
                <div class="foot">
                  <button class="btn" aria-label={`Edit: ${m.text}`} onclick={() => edit(m)}>Edit</button>
                  <button class="btn" aria-label={`Forget: ${m.text}`} onclick={() => assist.editMemory(m.id, '').then((f) => (found = f)).catch(failed)}>Forget</button>
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {:else}
      {#if found.on}<p class="mute">Nothing yet. The first memories come while you read a book with notes, questions or quiz answers.</p>{/if}
    {/each}
    {#if groups.length}
      <div class="all">
        {#if confirming}
          <span>Forget everything? This cannot be undone.</span>
          <button class="btn outline" onclick={() => void forgetAll().catch(failed)}>Forget</button>
          <button class="btn" onclick={() => (confirming = false)}>Keep</button>
        {:else}
          <button class="btn outline" onclick={() => (confirming = true)}>Forget everything</button>
        {/if}
      </div>
    {/if}
  {/if}
</main>

<style>
  main { flex: 1; min-height: 0; overflow: auto; padding: 36px clamp(28px, 7vw, 96px) 60px; display: flex; flex-direction: column; gap: 40px; }
  section, .all, main > p { width: 100%; max-width: 740px; flex: none; }
  .switch { display: flex; flex-direction: column; gap: 8px; }
  .switch label { display: flex; align-items: center; justify-content: space-between; gap: 16px; font: 600 18px/24px var(--ui-font); }
  .switch p { max-width: 640px; }
  input { width: 18px; height: 18px; accent-color: var(--blue); flex: none; }
  h2 { font: 600 18px/24px var(--ui-font); margin-bottom: 8px; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: baseline; gap: 16px; padding: 10px 0; border-top: 1px solid var(--line); }
  li p { flex: 1; min-width: 0; font: 400 17px/27px var(--book-font); overflow-wrap: anywhere; user-select: text; -webkit-user-select: text; }
  .foot { flex: none; color: var(--mute); }
  .all { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
</style>
