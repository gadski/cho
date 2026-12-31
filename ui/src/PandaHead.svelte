<svelte:options namespace="svg" />

<script lang="ts" module>
  export type Eyes = 'open' | 'shut' | 'happy' | 'dizzy' | 'cross' | 'down';
  export type Mouth = 'smile' | 'calm' | 'wide' | 'tongue';
</script>

<script lang="ts">
  // The panda's head, 48 wide and 46 high. It is the same on cards, in the chat and on the body.
  import { LOOKS, type Look, type LookName } from './lib/looks';

  let { eyes = 'open', mouth = 'smile', twitch = false, look = 'round' }: { eyes?: Eyes; mouth?: Mouth; twitch?: boolean; look?: LookName } = $props();
  const l: Look = $derived(LOOKS[look]);
  const [ex, ey, er] = $derived(l.ear);
  const [px, py, rx, ry, lean] = $derived(l.patch);
  const [x, y, r] = $derived(l.eye);
</script>

{#snippet eye(cx: number, cy: number, side: 1 | -1)}
  <circle class="pupil" {cx} {cy} {r} />
  {#if look === 'plush'}<circle class="shine" cx={cx + 1} cy={cy - 1.1} r="1" />
  {:else}<circle class="shine" cx={cx - r * 0.28} cy={cy - r * 0.41} r={r * 0.45} /><circle class="shine" cx={cx + r * 0.38} cy={cy + r * 0.49} r={r * 0.2} />{/if}
  {#if look === 'cub'}<circle class="shine" cx={cx + r * 0.5} cy={cy - r * 0.35} r={r * 0.15} />
  {:else if look === 'belly'}<path class="fur" d="M{cx - 5} {cy - 0.8}V{cy - 4.6}H{cx + 5}V{cy - 0.8}Z" /><path class="droop" d="M{cx - 4.3} {cy - 0.7 + side * 0.5}L{cx + 4.3} {cy - 0.7 - side * 0.5}" />{/if}
{/snippet}

<g class={['head', look]} style:--weight={l.weight}>
  {#each [1, -1] as side (side)}
    <g transform={side < 0 ? 'translate(48 0) scale(-1 1)' : undefined}>
      <g class={['ear', twitch && side > 0 && 'twitch']}>
        <circle class="fur line" cx={ex} cy={ey} r={er} /><circle class="inner" cx={ex + er * 0.14} cy={ey + er * 0.16} r={er * 0.52} />
      </g>
    </g>
  {/each}
  <path class="white" d={l.head} /><path class="shade" d={l.shade} /><path class="outline" d={l.head} />
  {#if look === 'dumpling'}<g class="sprout"><path class="twig" d="M24 9.500Q23.600 7 24.200 5" /><path class="leaf" d="M24.200 5.500C20-.500 15.500 .500 13.500 2.500 16 6.500 20.500 7.500 24.200 5.500ZM24.200 5.500C26.500-.500 31-1 33.500 .800 32 5 28 7.200 24.200 5.500Z" /></g>
  {:else if look === 'plush'}<path class="seam" d="M24 5.500V17" />{/if}
  <g class="face">
    <g class="fur"><ellipse cx={px} cy={py} {rx} {ry} transform="rotate({lean} {px} {py})" /><ellipse cx={48 - px} cy={py} {rx} {ry} transform="rotate({-lean} {48 - px} {py})" /></g>
    {#if look === 'plush'}<ellipse class="muzzle" cx="24" cy="32.600" rx="8.200" ry="6.200" />
    {:else if look === 'dumpling'}<g class="blush"><ellipse cx="6.800" cy="34" rx="3.200" ry="2" /><ellipse cx="41.200" cy="34" rx="3.200" ry="2" /></g>{/if}
    {#if eyes === 'open'}<g class="eyes">{@render eye(x, y, 1)}{@render eye(48 - x, y, -1)}</g>
    {:else if eyes === 'down'}<g class="eyes">{@render eye(x + 0.8, y + 1.8, 1)}{@render eye(47.2 - x, y + 1.8, -1)}</g>
    {:else if eyes === 'cross'}<g class="eyes">{@render eye(x + 2, y + 0.4, 1)}{@render eye(46 - x, y + 0.4, -1)}</g>
    {:else if eyes === 'shut'}<path class="lids" d="M{x - 3.4} {y}q3.200 3 6.400 0M{45 - x} {y}q3.200 3 6.400 0" />
    {:else if eyes === 'happy'}<path class="lids" d="M{x - 3.4} {y + 1.6}q3.200-4.200 6.400 0M{45 - x} {y + 1.6}q3.200-4.200 6.400 0" />
    {:else}<path class="lids" d="M{x - 2.8} {y - 2.5}l5 5m0-5l-5 5M{45.8 - x} {y - 2.5}l5 5m0-5l-5 5" />{/if}
    {#if mouth === 'wide'}<ellipse class="gape" cx="24" cy="36" rx="3.300" ry="3.600" /><path class="tongue" d="M22 37.600q2-1.600 4 0-2 2.300-4 0Z" />
    {:else if mouth === 'tongue'}<path class="gape" d="M19.500 32.800C19 38 29 38 28.500 32.800Z" /><path class="tongue lick" d="M21.500 34.500h5v4.500a2.500 2.500 0 0 1-5 0Z" />
    {:else}
      {#if mouth === 'smile' && look !== 'belly' && look !== 'plush'}<path class="gape" d="M20.700 32.800C20.700 39.600 27.300 39.600 27.300 32.800Q25.600 34 24 32.600 22.400 34 20.700 32.800Z" /><path class="tongue" d="M22.200 36.500q1.800-1.700 3.600 0-1.800 2.300-3.600 0Z" />{/if}
      <path class="lip" d={look === 'belly' ? 'M17.500 33.600q3.500 2.800 6.500-.400q3 3.200 6.500 .400' : 'M19.600 32.200q2.300 2.200 4.400 0q2.100 2.200 4.400 0'} />
    {/if}
    <path class="nose" d="M21.200 28.400C21.200 26.900 26.800 26.900 26.800 28.400 26.800 30 24.900 31.200 24 31.200S21.200 30 21.200 28.400Z" />
  </g>
</g>

<style>
  .head { --edge: var(--panda-dark); --fur-edge: var(--panda-dark); }
  .plush { --edge: color-mix(in srgb, var(--panda-fur) 38%, var(--panda-shade)); --fur-edge: var(--panda-fur); }
  .fur { fill: var(--panda-fur); }
  .white, .shine { fill: var(--panda-face); }
  .shade, .muzzle { fill: var(--panda-shade); }
  .muzzle { opacity: 0.6; }
  .inner { fill: var(--panda-face); opacity: 0.2; }
  .plush .inner { fill: var(--panda-tongue); opacity: 0.55; }
  .line, .outline { stroke: var(--fur-edge); stroke-width: calc(1.8px * var(--weight)); stroke-linejoin: round; }
  .outline { fill: none; stroke: var(--edge); }
  .pupil, .gape, .nose { fill: var(--panda-dark); }
  .tongue { fill: var(--panda-tongue); }
  .blush { fill: var(--panda-tongue); opacity: 0.5; }
  .lids, .lip { fill: none; stroke-linecap: round; stroke-linejoin: round; }
  .lids { stroke: var(--panda-face); stroke-width: 2; }
  .lip { stroke: var(--panda-dark); stroke-width: 1.5; }
  .droop { stroke: var(--panda-dark); stroke-width: 1.5; stroke-linecap: round; }
  .seam { fill: none; stroke: var(--edge); stroke-width: 1.2; stroke-dasharray: 2 1.6; }
  .twig { fill: none; stroke: var(--panda-dark); stroke-width: 1.6; }
  .leaf { fill: var(--panda-leaf); stroke: var(--panda-dark); stroke-width: 1.3; stroke-linejoin: round; }
  .twitch { animation: ear 6s ease-in-out infinite; transform-box: fill-box; transform-origin: 70% 90%; }
  @keyframes ear { 0%, 90%, 100% { transform: rotate(0); } 94% { transform: rotate(-16deg); } 97% { transform: rotate(6deg); } }
</style>
