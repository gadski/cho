<script lang="ts" module>
  /** The size of the panda on its strip. The strip is kept free of text and buttons. */
  export const WIDE = 55;
  export const TALL = 44;
</script>

<script lang="ts">
  // cho with its body, on the strip between the buttons and the text. It sits, takes naps, and wakes up again.
  import PandaHead from './PandaHead.svelte';

  let { left, calm, page, onclick }: {
    left: number;
    /** Something else has the reader's attention, so the panda sits still. */
    calm: boolean;
    /** Changes when the reader turns a page. */
    page: string;
    onclick: () => void;
  } = $props();

  const NAP = 14_000;
  const WAKING = 1200;
  /** On one page for this long, the reader is probably away. Then the panda sleeps without moving. */
  const AWAY = 4 * 60_000;

  let pose = $state<'sit' | 'nap' | 'wake'>('sit');
  let away = $state(false);
  let looking = $state(false);
  let hidden = $state(document.hidden);
  const query = matchMedia('(prefers-reduced-motion: reduce)');
  let reduced = $state(query.matches);
  const still = $derived(calm || away || hidden || reduced || looking);
  const asleep = $derived(away || pose === 'nap');

  $effect(() => {
    const change = () => (reduced = query.matches);
    query.addEventListener('change', change);
    return () => query.removeEventListener('change', change);
  });

  let seen = 0;
  $effect(() => {
    void page;
    seen = performance.now();
    away = false;
  });

  $effect(() => {
    if (still) return;
    let timer: ReturnType<typeof setTimeout>;
    const after = (ms: number, next: () => void) => (timer = setTimeout(next, ms));
    function sit() {
      pose = 'sit';
      if (performance.now() - seen > AWAY) away = true;
      else after(5000 + Math.random() * 7000, nap);
    }
    function nap() {
      pose = 'nap';
      after(NAP, () => { pose = 'wake'; after(WAKING, sit); });
    }
    sit();
    return () => { clearTimeout(timer); pose = 'sit'; };
  });

  const BODY = 'M30 25C38.200 25 42.800 31 42.800 37.500 42.800 43.500 38.200 46 30 46S17.200 43.500 17.200 37.500C17.200 31 21.800 25 30 25Z';
</script>

<svelte:document onvisibilitychange={() => (hidden = document.hidden)} />

<button style="left:{left}px;width:{WIDE}px;height:{TALL}px" aria-label="Discuss the book" {onclick} onpointerenter={() => (looking = true)} onpointerleave={() => (looking = false)}>
  <svg class={[asleep ? 'nap' : pose, still && 'still']} aria-hidden="true" width={WIDE} height={TALL} viewBox="0 0 60 48">
    <ellipse class="ground" cx="30" cy="46.300" rx="17" ry="1.700" />
    <path class="white" d={BODY} />
    <path class="shade" d="M42.800 37.500C42.800 43.500 38.200 46 30 46c-4 0-7-.600-9.200-1.900C32 45 40.200 42.500 42.800 37.500Z" />
    <path class="fur" d="M30 25C37.700 25 41.500 29.200 42.500 34.500 38.200 32.800 34.100 32.200 30 32.200S21.800 32.800 17.500 34.500C18.500 29.200 22.300 25 30 25Z" />
    <path class="outline" d={BODY} />
    <g class="fur line"><rect x="14.200" y="28.500" width="7.600" height="11.500" rx="3.800" transform="rotate(12 18 29.500)" /><rect x="38.200" y="28.500" width="7.600" height="11.500" rx="3.800" transform="rotate(-12 42 29.500)" /></g>
    {#each [18.7, 41.3] as x (x)}<ellipse class="fur line" cx={x} cy="41.800" rx="5.400" ry="4.500" /><ellipse class="white" cx={x + (x < 30 ? -1.3 : 1.3)} cy="42" rx="2.500" ry="2.700" />{/each}
    <g class="head"><g transform="translate(11.760 -1) scale(.76)"><PandaHead {asleep} gape={pose === 'wake' && !asleep} /></g></g>
    {#if asleep}<circle class="bubble" cx="36" cy="23.600" r="4.200" />{/if}
  </svg>
</button>

<style>
  button { position: fixed; top: 44px; z-index: 7; padding: 0; border: 0; border-radius: 10px; background: none; }
  svg { display: block; overflow: visible; }
  .ground { opacity: 0.13; }
  .fur { fill: var(--panda-fur); }
  .white { fill: var(--panda-face); }
  .shade { fill: var(--panda-shade); }
  .outline { fill: none; stroke: color-mix(in srgb, var(--panda-fur) 38%, var(--panda-shade)); stroke-width: 1; }
  .line { stroke: color-mix(in srgb, var(--panda-fur) 82%, var(--panda-face)); stroke-width: 1; }
  .bubble { fill: color-mix(in srgb, var(--panda-face) 65%, transparent); stroke: var(--panda-dark); stroke-width: 0.8; }

  .head { transform-origin: 30px 29px; transition: transform 0.5s ease-in-out; }
  .wake .head { transform: rotate(7deg) translateY(-1px); }
  .wake :global(.face) { transform: translate(3.5px, -2.5px); }
  .nap .head { transform: translateY(2.4px) rotate(5deg); animation: breathe 3.5s ease-in-out 0.5s infinite; }
  .bubble { transform-origin: 31.5px 21.6px; animation: bubble 3.5s ease-in-out 0.5s infinite backwards; }
  @keyframes breathe { 0%, 100% { transform: translateY(2.4px) rotate(5deg); } 50% { transform: translateY(1.2px) rotate(4deg); } }
  @keyframes bubble { 0%, 100% { transform: scale(0.25); } 50% { transform: scale(1.1); } }
  .still .head, .still .bubble { animation: none; transition: none; }
  .still .bubble { transform: scale(0.8); }
</style>
