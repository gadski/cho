<svelte:options namespace="svg" />

<script lang="ts" module>
  export type Eyes = 'open' | 'shut' | 'happy' | 'dizzy' | 'cross';
  export type Mouth = 'smile' | 'calm' | 'wide';
</script>

<script lang="ts">
  // The panda's head, 48 wide and 46 high. It is the same on cards, in the chat and on the body.
  let { eyes = 'open', mouth = 'smile', twitch = false }: { eyes?: Eyes; mouth?: Mouth; twitch?: boolean } = $props();
</script>

{#snippet eye(x: number)}
  <circle class="pupil" cx={x} cy="25" r="3.900" /><circle class="shine" cx={x - 1.1} cy="23.400" r="1.750" /><circle class="shine" cx={x + 1.5} cy="26.900" r=".800" />
{/snippet}

<g class={['ear', twitch && 'twitch']}><circle class="fur line" cx="9" cy="9.500" r="6.900" /><path class="inner" d="M5.800 11.500a4 4 0 0 1 5.700-5.200Z" /></g>
<g class="ear"><circle class="fur line" cx="39" cy="9.500" r="6.900" /><path class="inner" d="M42.200 11.500a4 4 0 0 0-5.700-5.200Z" /></g>
<path class="white" d="M24 5C34.500 5 42 11.500 44.600 21 47.400 32 39.500 42.500 24 42.500S.600 32 3.400 21C6 11.500 13.500 5 24 5Z" />
<path class="shade" d="M44.600 21C47.400 32 39.500 42.500 24 42.500c-7.500 0-13.200-2.400-16.800-6.200 5 2.600 11 3.400 17 2.700C36.500 37.600 43.500 31 44.600 21Z" />
<path class="outline" d="M24 5C34.500 5 42 11.500 44.600 21 47.400 32 39.500 42.500 24 42.500S.600 32 3.400 21C6 11.500 13.500 5 24 5Z" />
<g class="face">
  <g class="fur"><ellipse cx="13.400" cy="25.200" rx="6.400" ry="7.600" transform="rotate(28 13.400 25.200)" /><ellipse cx="34.600" cy="25.200" rx="6.400" ry="7.600" transform="rotate(-28 34.600 25.200)" /></g>
  {#if eyes === 'open'}<g class="eyes">{@render eye(14.4)}{@render eye(33.6)}</g>
  {:else if eyes === 'cross'}<g class="eyes">{@render eye(16.4)}{@render eye(31.6)}</g>
  {:else if eyes === 'shut'}<path class="lids" d="M10.800 25q3.200 3 6.400 0M30.800 25q3.200 3 6.400 0" />
  {:else if eyes === 'happy'}<path class="lids" d="M10.800 26.800q3.200-4.200 6.400 0M30.800 26.800q3.200-4.200 6.400 0" />
  {:else}<path class="lids" d="M11.400 22.600l5 5m0-5l-5 5M31.600 22.600l5 5m0-5l-5 5" />{/if}
  {#if mouth === 'smile'}<path class="gape" d="M20.700 32.800C20.700 39.600 27.300 39.600 27.300 32.800Q25.600 34 24 32.600 22.400 34 20.700 32.800Z" /><path class="tongue" d="M22.200 36.500q1.800-1.700 3.600 0-1.800 2.300-3.600 0Z" />
  {:else if mouth === 'wide'}<ellipse class="gape" cx="24" cy="36" rx="3.300" ry="3.600" /><path class="tongue" d="M22 37.600q2-1.600 4 0-2 2.300-4 0Z" />{/if}
  {#if mouth !== 'wide'}<path class="lip" d="M19.600 32.200q2.300 2.200 4.400 0q2.100 2.200 4.400 0" />{/if}
  <path class="nose" d="M21.200 28.400C21.200 26.900 26.800 26.900 26.800 28.400 26.800 30 24.900 31.200 24 31.200S21.200 30 21.200 28.400Z" />
</g>

<style>
  .fur { fill: var(--panda-fur); }
  .white, .shine { fill: var(--panda-face); }
  .shade { fill: var(--panda-shade); }
  .inner { fill: var(--panda-face); opacity: 0.22; }
  .line, .outline { stroke: var(--panda-dark); stroke-width: 1.8; }
  .outline { fill: none; }
  .pupil, .gape, .nose { fill: var(--panda-dark); }
  .tongue { fill: var(--panda-tongue); }
  .lids, .lip { fill: none; stroke-linecap: round; stroke-linejoin: round; }
  .lids { stroke: var(--panda-face); stroke-width: 2; }
  .lip { stroke: var(--panda-dark); stroke-width: 1.5; }
  .twitch { animation: ear 6s ease-in-out infinite; transform-box: fill-box; transform-origin: 70% 90%; }
  @keyframes ear { 0%, 90%, 100% { transform: rotate(0); } 94% { transform: rotate(-16deg); } 97% { transform: rotate(6deg); } }
</style>
