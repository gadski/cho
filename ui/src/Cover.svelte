<script lang="ts">
  import type { Book } from './lib/api';

  let { book, width, height }: { book: Book; width: number; height: number } = $props();

  const PAPERS = [['#22357F', '#FFFFFF'], ['#F2B632', '#1C2028'], ['#CFE3DA', '#14342B'], ['#B23A2E', '#FFFFFF'], ['#1F2A2E', '#F4F6F5']];
  const paper = $derived(PAPERS[parseInt(book.id.slice(0, 4), 16) % PAPERS.length]);
  let broken = $state(false);
</script>

<span class="cover" style:max-width="{width}px" style:height="{height}px">
  {#if book.cover && !broken}
    <img src={book.cover} alt="" onerror={() => (broken = true)} />
  {:else}
    <span class="plain" style:width="{width}px" style:background={paper[0]} style:color={paper[1]} style:font-size="{width / 9}px">
      <b>{book.title}</b><small>{book.author}</small>
    </span>
  {/if}
</span>

<style>
  .cover { display: flex; align-items: flex-end; flex: none; }
  img, .plain { border-radius: 3px; box-shadow: 0 1px 2px rgb(0 0 0 / 0.25), 0 8px 20px rgb(20 25 40 / 0.16); }
  img { max-width: 100%; max-height: 100%; }
  .plain { height: 100%; padding: 16px; display: flex; flex-direction: column; justify-content: space-between; text-align: left; overflow: hidden; }
  b { font-weight: 600; line-height: 1.14; letter-spacing: -0.01em; overflow-wrap: anywhere; }
  small { font: 500 13px/17px var(--ui-font); }
</style>
