<script lang="ts">
  let { size = 32, busy = false }: { size?: number; busy?: boolean } = $props();
</script>

{#snippet side()}
  <path transform="translate(14 -3) rotate(-20) scale(.95)" d="M0 -9a9 9 0 0 1 9 9c0 9-6 16-15 18 4-3 6.500-6 7-9.200A9 9 0 1 1 0 -9Z" />
  <path transform="translate(9 13) rotate(10) scale(.55)" d="M0 -9a9 9 0 0 1 9 9c0 9-6 16-15 18 4-3 6.500-6 7-9.200A9 9 0 1 1 0 -9Z" />
{/snippet}

<svg aria-hidden="true" width={size} height={(size * 42) / 50} viewBox="-25 -17 50 42">
  <g class={[busy && 'busy']}>{@render side()}<g transform="scale(-1 1)">{@render side()}</g></g>
  <path class="body" d="M0 -4v20M0 -4l-4-8M0 -4l4-8" />
</svg>

<style>
  svg { display: block; overflow: visible; flex: none; fill: var(--blue); }
  .body { fill: none; stroke: var(--blue); stroke-width: 2; stroke-linecap: round; }
  .busy { transform-origin: 0 0; animation: flap 0.5s ease-in-out infinite; }
  @keyframes flap { 50% { transform: scaleX(0.35); } }
</style>
