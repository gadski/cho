<script lang="ts" module>
  /** What the panda is doing: eyes closed, looking at you, chewing bamboo, or holding the edge of a card. */
  export type Mood = 'rest' | 'comment' | 'thinking' | 'open';
  export const PANDA_RATIO = 46 / 48;
</script>

<script lang="ts">
  import { MOVES, type Move } from './lib/idle';

  let { mood = 'comment', size = 32, twitch = false, move = null }: {
    mood?: Mood; size?: number; twitch?: boolean;
    /** What it does in its sleep right now. Only for `rest`. */
    move?: Move | null;
  } = $props();
</script>

<!-- The drawing comes from the design's panda-*.svg. It is inline because it takes its colours from the theme. -->
<svg class={[mood, move ?? 'still']} style:--time={move && `${MOVES[move].time}ms`} aria-hidden="true" width={size} height={size * PANDA_RATIO} viewBox="0 0 48 46">
  <g class="whole">
    <g class="dark"><circle class={['left-ear', twitch && 'twitch']} cx="9.5" cy="9.5" r="7" /><circle class="right-ear" cx="38.5" cy="9.5" r="7" /></g>
    <path class="head" d="M24 5.500c11.500 0 20 8 20 18.500S35.500 42 24 42 4 34.500 4 24 12.500 5.500 24 5.500Z" />
    <g class="face">
      <g class="dark">
        <ellipse cx="15" cy="24.5" rx="5.6" ry="7" transform="rotate(28 15 24.5)" />
        <ellipse cx="33" cy="24.5" rx="5.6" ry="7" transform="rotate(-28 33 24.5)" />
        <ellipse cx="24" cy="31" rx="3" ry="2.1" />
      </g>
      {#if mood === 'rest'}<path class="lids" d="M12.800 24.500q2.800 2.600 5.600 0M29.600 24.500q2.800 2.600 5.600 0" />{/if}
      <g class="eyes"><circle cx="15.6" cy="24.5" r="2.3" /><circle cx="32.4" cy="24.5" r="2.3" /></g>
      <path class="mouth" d="M20.800 35.200q1.700 1.500 3.200 0q1.500 1.500 3.200 0" />
      {#if move === 'yawn'}<ellipse class="dark wide" cx="24" cy="37.2" rx="3.4" ry="3.5" />{/if}
    </g>
    {#if move === 'bubble'}<circle class="balloon" cx="32.5" cy="35.5" r="6.2" />{/if}
  </g>
  {#if move === 'knead'}
    <g class="dark"><rect class="paw" x="7" y="36.5" width="10" height="8.5" rx="4.2" /><rect class="paw second" x="31" y="36.5" width="10" height="8.5" rx="4.2" /></g>
  {/if}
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
  .balloon { fill: color-mix(in srgb, var(--panda-face) 65%, transparent); stroke: var(--panda-dark); stroke-width: 1.3; }
  .twitch { animation: ear 6s ease-in-out infinite; }
  .bamboo { animation: chew 0.9s ease-in-out infinite; transform-origin: 25px 35px; }
  @keyframes ear { 0%, 90%, 100% { transform: rotate(0); } 94% { transform: rotate(-16deg); } 97% { transform: rotate(6deg); } }
  @keyframes chew { 0%, 100% { transform: rotate(-3deg); } 50% { transform: rotate(5deg); } }

  /* Asleep, the open eyes are there but shut flat. The pointer wakes the panda, unless it is in the middle of a move. */
  .left-ear { transform-box: fill-box; transform-origin: 70% 90%; }
  .right-ear { transform-box: fill-box; transform-origin: 30% 90%; }
  .whole { transform-origin: 24px 42px; }
  .eyes { transform-origin: 24px 24.5px; }
  .rest .eyes { transform: scaleY(0); }
  :global(button:hover) > :global(span) > .rest.still .eyes, :global(button:focus-visible) > :global(span) > .rest.still .eyes { transform: none; }
  :global(button:hover) > :global(span) > .rest.still .lids, :global(button:focus-visible) > :global(span) > .rest.still .lids { opacity: 0; }

  /* What it does in its sleep, one move at a time (lib/idle.ts). Each begins and ends at rest. */
  svg :is(.whole, .face, .left-ear, .right-ear, .eyes, .lids, .mouth, .wide, .paw, .balloon) { animation-duration: var(--time); animation-timing-function: ease-in-out; }

  /* One ear flicks twice, as at a fly. */
  .ear .right-ear { animation-name: flick; }
  @keyframes flick { 0%, 100% { transform: none; } 18% { transform: rotate(20deg); } 36% { transform: rotate(-4deg); } 56% { transform: rotate(15deg); } 78% { transform: rotate(-3deg); } }

  /* Opens its eyes, looks over at the page, and goes back to sleep. */
  .peek .eyes { animation-name: peek-eyes; }
  .peek .lids { animation-name: peek-lids; }
  .peek .face { animation-name: peek-face; }
  .peek .whole { animation-name: peek-whole; }
  @keyframes peek-eyes { 0%, 10%, 92%, 100% { transform: scaleY(0); } 18%, 50%, 60%, 82% { transform: scaleY(1); } 55% { transform: scaleY(0.1); } }
  @keyframes peek-lids { 0%, 10%, 92%, 100% { opacity: 1; } 14%, 88% { opacity: 0; } }
  @keyframes peek-face { 0%, 20%, 84%, 100% { transform: none; } 34%, 70% { transform: translate(-2.6px, 0.6px); } }
  @keyframes peek-whole { 0%, 20%, 86%, 100% { transform: none; } 34%, 70% { transform: rotate(-4deg); } }

  /* Nods off, catches itself, and nods off again. */
  .nod .whole { animation-name: nod-whole; }
  .nod .face { animation-name: nod-face; }
  .nod .eyes { animation-name: nod-eyes; }
  .nod .lids { animation-name: nod-lids; }
  @keyframes nod-whole { 0%, 100% { transform: none; } 48% { transform: translateY(2.4px) rotate(7deg); } 56% { transform: translateY(-1.6px) rotate(-1deg); } 62%, 80% { transform: none; } }
  @keyframes nod-face { 0%, 62%, 100% { transform: none; } 48% { transform: translateY(2.4px); } 56% { transform: translateY(-1px); } }
  @keyframes nod-eyes { 0%, 50%, 88%, 100% { transform: scaleY(0); } 55%, 74% { transform: scaleY(1); } }
  @keyframes nod-lids { 0%, 50%, 86%, 100% { opacity: 1; } 53%, 82% { opacity: 0; } }

  /* A yawn, with the ears back. */
  .yawn .whole { animation-name: yawn-whole; }
  .yawn .face { animation-name: yawn-face; }
  .yawn .mouth { animation-name: yawn-mouth; }
  .yawn .left-ear { animation-name: yawn-left; }
  .yawn .right-ear { animation-name: yawn-right; }
  .wide { transform-origin: 24px 35px; animation-name: yawn-wide; }
  @keyframes yawn-whole { 0%, 100% { transform: none; } 30%, 62% { transform: translateY(-1px) rotate(-5deg) scaleY(1.04); } 82% { transform: translateY(0.6px) scaleY(0.98); } }
  @keyframes yawn-face { 0%, 84%, 100% { transform: none; } 30%, 62% { transform: translateY(-2.4px); } }
  @keyframes yawn-mouth { 0%, 12%, 80%, 100% { opacity: 1; } 18%, 74% { opacity: 0; } }
  @keyframes yawn-wide { 0%, 10%, 82%, 100% { transform: scale(0); } 32%, 60% { transform: scale(1); } }
  @keyframes yawn-left { 0%, 84%, 100% { transform: none; } 32%, 62% { transform: rotate(-13deg); } }
  @keyframes yawn-right { 0%, 84%, 100% { transform: none; } 32%, 62% { transform: rotate(13deg); } }

  /* Two paws come up and pat, left, right, left, right, as a cat does on a blanket. */
  .paw { transform-box: fill-box; transform-origin: center; animation-name: pat-left; }
  .paw.second { animation-name: pat-right; }
  .knead .whole { animation-name: knead-whole; }
  @keyframes pat-left { 0%, 100% { transform: translateY(-2px) scale(0); } 14%, 34%, 58%, 86% { transform: none; } 24%, 48% { transform: translateY(-3.4px); } }
  @keyframes pat-right { 0%, 6%, 100% { transform: translateY(-2px) scale(0); } 20%, 24%, 46%, 70%, 86% { transform: none; } 36%, 60% { transform: translateY(-3.4px); } }
  @keyframes knead-whole { 0%, 14%, 76%, 100% { transform: none; } 24%, 48% { transform: rotate(3deg); } 36%, 60% { transform: rotate(-3deg); } }

  /* A sleep bubble grows and shrinks with two breaths, then pops and wakes it for a moment. */
  .balloon { transform-origin: 27px 32px; animation-name: balloon; }
  .bubble .eyes { animation-name: bubble-eyes; }
  .bubble .lids { animation-name: bubble-lids; }
  .bubble .whole { animation-name: bubble-whole; }
  @keyframes balloon { 0% { transform: scale(0); opacity: 1; } 22% { transform: scale(0.75); } 38% { transform: scale(0.4); } 68% { transform: scale(1.15); opacity: 1; } 71%, 100% { transform: scale(1.6); opacity: 0; } }
  @keyframes bubble-eyes { 0%, 70%, 92%, 100% { transform: scaleY(0); } 73%, 79%, 83%, 88% { transform: scaleY(1); } 81% { transform: scaleY(0.1); } }
  @keyframes bubble-lids { 0%, 70%, 92%, 100% { opacity: 1; } 72%, 89% { opacity: 0; } }
  @keyframes bubble-whole { 0%, 100% { transform: none; } 22% { transform: translateY(-0.6px); } 38% { transform: translateY(0.4px); } 68% { transform: translateY(-0.8px); } 72% { transform: translateY(-2px); } 78% { transform: none; } }
</style>
