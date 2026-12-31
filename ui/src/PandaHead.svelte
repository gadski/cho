<svelte:options namespace="svg" />

<script lang="ts">
  // The panda's head, 48 wide and 46 high. It is the same on cards, in the chat and on the body.
  let { asleep = false, gape = false, twitch = false }: { asleep?: boolean; gape?: boolean; twitch?: boolean } = $props();
  const EDGE = 'M24 4.500C36 4.500 44.500 13 44.500 24S36 42.800 24 42.800 3.500 35 3.500 24 12 4.500 24 4.500Z';
</script>

{#each [undefined, 'translate(48 0) scale(-1 1)'] as mirror, i (i)}
  <g transform={mirror}><g class={['ear', twitch && !mirror && 'twitch']}><circle class="fur" cx="8" cy="9" r="8.700" /><circle class="inner" cx="9.100" cy="10.300" r="4.200" /></g></g>
{/each}
<path class="white" d={EDGE} />
<path class="shade" d="M44.500 24C44.500 35 36 42.800 24 42.800 16 42.800 9.800 39.400 6.400 34.200 11 37.800 17 39.400 24 39 34.500 38.400 42.500 33 44.500 24Z" />
<path class="outline" d={EDGE} />
<g class="face">
  <g class="fur"><ellipse cx="14" cy="23" rx="5.800" ry="7.400" transform="rotate(34 14 23)" /><ellipse cx="34" cy="23" rx="5.800" ry="7.400" transform="rotate(-34 34 23)" /></g>
  <ellipse class="muzzle" cx="24" cy="32.600" rx="8.200" ry="6.200" />
  {#if asleep}<path class="lids" d="M11.600 23.400q3.200 3 6.400 0M30 23.400q3.200 3 6.400 0" />
  {:else}{#each [15, 33] as x (x)}<circle class="dark" cx={x} cy="23.400" r="3.100" /><circle class="white" cx={x + 1} cy="22.300" r="1" />{/each}{/if}
  {#if gape}<ellipse class="dark" cx="24" cy="36" rx="3.300" ry="3.600" /><path class="tongue" d="M22 37.600q2-1.600 4 0-2 2.300-4 0Z" />
  {:else}<path class="lip" d="M19.600 32.200q2.300 2.200 4.400 0q2.100 2.200 4.400 0" />{/if}
  <path class="dark" d="M21.200 28.400C21.200 26.900 26.800 26.900 26.800 28.400 26.800 30 24.900 31.200 24 31.200S21.200 30 21.200 28.400Z" />
</g>

<style>
  .fur { fill: var(--panda-fur); }
  .white { fill: var(--panda-face); }
  .shade, .muzzle { fill: var(--panda-shade); }
  .muzzle { opacity: 0.6; }
  .inner { fill: var(--panda-tongue); opacity: 0.55; }
  /* Soft, as on a toy: no black outline. */
  .outline { fill: none; stroke: color-mix(in srgb, var(--panda-fur) 38%, var(--panda-shade)); stroke-width: 1.45; }
  .dark { fill: var(--panda-dark); }
  .tongue { fill: var(--panda-tongue); }
  .lids, .lip { fill: none; stroke-linecap: round; stroke-linejoin: round; }
  .lids { stroke: var(--panda-face); stroke-width: 2; }
  .lip { stroke: var(--panda-dark); stroke-width: 1.5; }
  .twitch { animation: ear 6s ease-in-out infinite; transform-box: fill-box; transform-origin: 70% 90%; }
  @keyframes ear { 0%, 90%, 100% { transform: rotate(0); } 94% { transform: rotate(-16deg); } 97% { transform: rotate(6deg); } }
</style>
