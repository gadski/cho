<svelte:options namespace="svg" />

<script lang="ts" module>
  export type Eyes = 'open' | 'shut' | 'happy' | 'dizzy' | 'cross';
</script>

<script lang="ts">
  // The panda's head, 48 wide and 46 high. It is the same on cards, in the chat and on the body.
  let { eyes = 'open', mouth = 'smile', twitch = false }: { eyes?: Eyes; mouth?: 'smile' | 'wide'; twitch?: boolean } = $props();
</script>

<g class="dark"><circle class={[twitch && 'twitch']} cx="9.5" cy="9.5" r="7" /><circle cx="38.5" cy="9.5" r="7" /></g>
<path class="head" d="M24 5.500c11.500 0 20 8 20 18.500S35.500 42 24 42 4 34.500 4 24 12.500 5.500 24 5.500Z" />
<g class="face">
  <g class="dark">
    <ellipse cx="15" cy="24.5" rx="5.6" ry="7" transform="rotate(28 15 24.5)" />
    <ellipse cx="33" cy="24.5" rx="5.6" ry="7" transform="rotate(-28 33 24.5)" />
    <ellipse cx="24" cy="31" rx="3" ry="2.1" />
  </g>
  {#if eyes === 'open'}<g class="eyes"><circle cx="15.6" cy="24.5" r="2.3" /><circle cx="32.4" cy="24.5" r="2.3" /></g>
  {:else if eyes === 'cross'}<g class="eyes"><circle cx="18" cy="26" r="2.3" /><circle cx="30" cy="26" r="2.3" /></g>
  {:else if eyes === 'shut'}<path class="lids" d="M12.800 24.500q2.800 2.600 5.600 0M29.600 24.500q2.800 2.600 5.600 0" />
  {:else if eyes === 'happy'}<path class="lids" d="M12.800 25.800q2.800-3.400 5.600 0M29.600 25.800q2.800-3.400 5.600 0" />
  {:else}<path class="lids" d="M13.200 22.300l4.800 4.800m0-4.800l-4.800 4.800M30 22.300l4.800 4.800m0-4.800l-4.800 4.800" />{/if}
  {#if mouth === 'wide'}<ellipse class="dark" cx="24" cy="36.900" rx="3.200" ry="3.200" />
  {:else}<path class="mouth" d="M20.800 35.200q1.700 1.500 3.200 0q1.500 1.500 3.200 0" />{/if}
</g>

<style>
  .dark { fill: var(--panda-dark); }
  .head { fill: var(--panda-face); stroke: var(--panda-dark); stroke-width: 1.6; }
  .eyes { fill: var(--panda-face); }
  .lids, .mouth { fill: none; stroke-linecap: round; }
  .lids { stroke: var(--panda-face); stroke-width: 1.7; }
  .mouth { stroke: var(--panda-dark); stroke-width: 1.4; }
  .twitch { animation: ear 6s ease-in-out infinite; transform-box: fill-box; transform-origin: 70% 90%; }
  @keyframes ear { 0%, 90%, 100% { transform: rotate(0); } 94% { transform: rotate(-16deg); } 97% { transform: rotate(6deg); } }
</style>
