<script lang="ts" module>
  /** What the panda is doing: looking at you, chewing bamboo, or holding the edge of a card. */
  export type Mood = 'comment' | 'thinking' | 'open';
  export const PANDA_RATIO = 46 / 48;
</script>

<script lang="ts">
  import PandaHead from './PandaHead.svelte';

  let { mood = 'comment', size = 32, twitch = false }: { mood?: Mood; size?: number; twitch?: boolean } = $props();
</script>

<!-- The drawing comes from the design's panda-*.svg. It is inline because it takes its colours from the theme. -->
<svg aria-hidden="true" width={size} height={size * PANDA_RATIO} viewBox="0 0 48 46">
  <PandaHead {twitch} mouth={mood === 'thinking' ? 'calm' : 'smile'} />
  {#if mood === 'thinking'}
    <g class="bamboo"><path class="edge" d="M25 35.500L45 29.500" /><path class="leaf" d="M39 31c1-5 4-7 8-7.500-.500 4-3 7-8 7.500Z" /><path class="stem" d="M25 35.500L45 29.500" /></g>
  {:else if mood === 'open'}
    <g class="paws"><rect x="7" y="37.5" width="10" height="8.5" rx="4.2" /><rect x="31" y="37.5" width="10" height="8.5" rx="4.2" /></g>
  {/if}
</svg>

<style>
  svg { display: block; overflow: visible; flex: none; }
  .paws { fill: var(--panda-fur); stroke: var(--panda-dark); stroke-width: 1.8; }
  .stem { stroke: var(--panda-leaf); stroke-width: 3; stroke-linecap: round; }
  .edge { stroke: var(--panda-dark); stroke-width: 6; stroke-linecap: round; }
  .leaf { fill: var(--panda-leaf); stroke: var(--panda-dark); stroke-width: 1.4; stroke-linejoin: round; }
  .bamboo { animation: chew 0.9s ease-in-out infinite; transform-origin: 25px 35px; }
  @keyframes chew { 0%, 100% { transform: rotate(-3deg); } 50% { transform: rotate(5deg); } }
</style>
