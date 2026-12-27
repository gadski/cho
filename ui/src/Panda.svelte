<script lang="ts" module>
  /** What the panda is doing: eyes closed, looking at you, chewing bamboo, or holding the edge of a card. */
  export type Mood = 'rest' | 'comment' | 'thinking' | 'open';
  export const PANDA_RATIO = 46 / 48;
</script>

<script lang="ts">
  let { mood = 'comment', size = 32, twitch = false }: { mood?: Mood; size?: number; twitch?: boolean } = $props();
</script>

<!-- The drawing comes from the design's panda-*.svg. It is inline because it takes its colours from the theme. -->
<svg aria-hidden="true" width={size} height={size * PANDA_RATIO} viewBox="0 0 48 46">
  <g class="dark"><circle class={[twitch && 'ear']} cx="9.5" cy="9.5" r="7" /><circle cx="38.5" cy="9.5" r="7" /></g>
  <path class="head" d="M24 5.500c11.500 0 20 8 20 18.500S35.500 42 24 42 4 34.500 4 24 12.500 5.500 24 5.500Z" />
  <g class="dark">
    <ellipse cx="15" cy="24.5" rx="5.6" ry="7" transform="rotate(28 15 24.5)" />
    <ellipse cx="33" cy="24.5" rx="5.6" ry="7" transform="rotate(-28 33 24.5)" />
    <ellipse cx="24" cy="31" rx="3" ry="2.1" />
  </g>
  {#if mood === 'rest'}<path class="lids" d="M12.800 24.500q2.800 2.600 5.600 0M29.600 24.500q2.800 2.600 5.600 0" />
  {:else}<g class="eyes"><circle cx="15.6" cy="24.5" r="2.3" /><circle cx="32.4" cy="24.5" r="2.3" /></g>{/if}
  <path class="mouth" d="M20.800 35.200q1.700 1.500 3.200 0q1.500 1.500 3.200 0" />
  {#if mood === 'thinking'}
    <g class="bamboo"><path class="stem" d="M25 35.500L45 29.500" /><path class="leaf" d="M39 31c1-5 4-7 8-7.500-.500 4-3 7-8 7.500Z" /></g>
  {:else if mood === 'open'}
    <g class="dark"><rect x="7" y="37.5" width="10" height="8.5" rx="4.2" /><rect x="31" y="37.5" width="10" height="8.5" rx="4.2" /></g>
  {/if}
</svg>

<style>
  svg { display: block; overflow: visible; flex: none; }
  .dark { fill: var(--panda-dark); }
  .head { fill: var(--panda-face); stroke: var(--panda-dark); stroke-width: 1.6; }
  .eyes { fill: var(--panda-face); }
  .lids, .mouth, .stem { fill: none; stroke-linecap: round; }
  .lids { stroke: var(--panda-face); stroke-width: 1.7; }
  .mouth { stroke: var(--panda-dark); stroke-width: 1.4; }
  .stem { stroke: var(--panda-leaf); stroke-width: 3.6; }
  .leaf { fill: var(--panda-leaf); }
  .ear { animation: ear 6s ease-in-out infinite; transform-box: fill-box; transform-origin: 70% 90%; }
  .bamboo { animation: chew 0.9s ease-in-out infinite; transform-origin: 25px 35px; }
  @keyframes ear { 0%, 90%, 100% { transform: rotate(0); } 94% { transform: rotate(-16deg); } 97% { transform: rotate(6deg); } }
  @keyframes chew { 0%, 100% { transform: rotate(-3deg); } 50% { transform: rotate(5deg); } }
</style>
