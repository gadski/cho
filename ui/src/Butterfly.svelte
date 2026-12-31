<script lang="ts">
  // What cho chases. Its body is in the middle, so that a place for it is the place of the body.
</script>

<svg aria-hidden="true" width="15" height="13" viewBox="-7.500 -6.500 15 13">
  {#each ['left', 'right'] as side (side)}
    <g transform={side === 'left' ? 'scale(-1 1)' : undefined}><path class="wing" d="M.500 0C2-5 6-6.500 7-4.500S5 .500 .500 0ZM.500 0C4 .500 6 2.500 5 4.500S1.500 5 .500 0Z" /></g>
  {/each}
  <path class="self" d="M0-2.500V3" />
</svg>

<style>
  /* Blue is the colour of what belongs to cho. */
  svg { display: block; overflow: visible; }
  .wing { fill: var(--blue); animation: flap 0.24s ease-in-out infinite alternate; }
  .self { stroke: var(--ink); stroke-width: 1.200; stroke-linecap: round; }
  @keyframes flap { from { transform: none; } to { transform: scaleX(0.25); } }
</style>
