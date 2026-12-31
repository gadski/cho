<script lang="ts">
  // cho lives on the strip between the buttons and the text, over the whole width of the page.
  import { untrack } from 'svelte';
  import Butterfly from './Butterfly.svelte';
  import Cho from './Cho.svelte';
  import type { LookName } from './lib/looks';
  import { ACTS, AWAY, choose, END, pause, QUIET, TALL, WIDE, type ActName, type Pose, type Step } from './lib/roam';

  let { width, calm, page, onclick, look = 'round', x = $bindable() }: {
    width: number;
    /** Something else has the reader's attention, so the panda sits still. */
    calm: boolean;
    /** Changes when the reader turns a page. */
    page: string | null;
    onclick: () => void;
    look?: LookName;
    /** Where it is, so that it comes back to the same place after it sat on a card. */
    x: number;
  } = $props();

  let pose = $state<Pose>('sit');
  let way = $state<1 | -1>(1);
  let ms = $state(1000);
  let turns = $state(1);
  let flying = $state(false);
  let skin = $state<number>();
  let away = $state(false);
  let looking = $state(false);
  let hidden = $state(document.hidden);
  let button: HTMLElement;
  let butterfly = $state<HTMLElement>();
  const query = matchMedia('(prefers-reduced-motion: reduce)');
  let reduced = $state(query.matches);
  const still = $derived(calm || away || hidden || reduced || looking);

  const at = (left: number) => `translateX(${left}px)`;
  const inside = $derived(Math.min(Math.max(x, END), Math.max(END, width - WIDE - END)));

  let seen = 0;
  $effect(() => {
    void page;
    seen = performance.now();
    away = false;
  });

  /** Plays acts until the returned function is called. The panda then stays where it is. */
  function live(): () => void {
    let timer: ReturnType<typeof setTimeout>;
    let moving: Animation | undefined;
    let flight: Animation | undefined;
    let from = x;
    let step: Step | undefined;
    let before: ActName | null = null;
    let funny: ActName | null = null;

    function rest() {
      pose = 'sit';
      flying = false;
      skin = undefined;
      if (performance.now() - seen > AWAY) return void (away = true);
      timer = setTimeout(() => {
        const next = choose(before, funny);
        if (!(next in QUIET)) funny = next;
        before = next;
        play(ACTS[next](x, width, Math.random));
      }, pause());
    }

    function play([now, ...later]: Step[]) {
      if (!now) return rest();
      step = now;
      from = x;
      if (now.to !== undefined && now.to !== x) {
        const right = now.to > x;
        // A sneeze throws it backwards.
        way = right === (now.pose !== 'sneeze') ? 1 : -1;
        turns = Math.max(1, Math.round(Math.abs(now.to - x) / (Math.PI * TALL * 0.8)));
        const easing = now.pose === 'roll' ? 'cubic-bezier(0.35, 0.05, 0.6, 1)' : now.pose === 'sneeze' ? 'ease-out' : 'linear';
        moving = button.animate({ transform: [at(x), at(now.to)] }, { duration: now.ms, easing, fill: 'forwards' });
      } else if (now.fly && now.pose === 'watch') way = now.fly[0][0] > x + WIDE / 2 ? 1 : -1;
      pose = now.pose;
      ms = now.ms;
      skin = now.skin;
      flight?.cancel();
      flying = !!now.fly;
      if (now.fly) {
        flight = butterfly!.animate({ transform: now.fly.map(([left, top]) => `translate(${left}px, ${top}px)`) }, { duration: now.ms, fill: 'forwards', easing: 'linear' });
      }
      timer = setTimeout(() => {
        if (now.to !== undefined) x = now.to;
        moving?.cancel();
        step = undefined;
        play(later);
      }, now.ms);
    }

    rest();
    return () => {
      clearTimeout(timer);
      if (step?.to !== undefined) x = moving?.effect?.getComputedTiming().progress != null
        ? from + (step.to - from) * moving.effect.getComputedTiming().progress! : from;
      moving?.cancel();
      flight?.cancel();
      flying = false;
      skin = undefined;
      pose = 'sit';
    };
  }

  $effect(() => {
    void width; // An act is made for one width.
    if (still) return;
    return untrack(() => { x = inside; return live(); });
  });
</script>

<svelte:document onvisibilitychange={() => (hidden = document.hidden)} />

<div class="strip" style:width="{width}px">
  {#if skin !== undefined}<svg class="skin" style:left="{skin - 9}px" aria-hidden="true" width="18" height="10" viewBox="0 0 18 10"><path d="M8 1.500C5 3 2 5 1 8.500 4 8.500 6 7.500 7.500 6 7.500 7.500 8 8.500 9.500 9 10.800 8 11 7 10.800 5.800 12.500 7.500 14.500 8.500 17 8.300 16 5 13 2.500 10.200 1.500Z" /></svg>{/if}
  <button bind:this={button} style:transform={at(inside)} style:width="{WIDE}px" style:height="{TALL}px" style:--turns={turns}
    aria-label="Discuss the book" {onclick} onpointerenter={() => (looking = true)} onpointerleave={() => (looking = false)}>
    <Cho pose={away ? 'nap' : pose} {way} {ms} {still} {look} />
  </button>
  <span bind:this={butterfly} hidden={!flying}><Butterfly /></span>
</div>

<style>
  .strip { position: fixed; left: 0; top: 44px; height: 44px; z-index: 7; pointer-events: none; }
  button { position: absolute; left: 0; top: 0; padding: 0; border: 0; border-radius: 10px; background: none; pointer-events: auto; }
  .skin { position: absolute; bottom: 0; fill: #F7CE46; stroke: var(--panda-dark); stroke-width: 1.1; stroke-linejoin: round; }
  span { position: absolute; left: -7px; top: -6px; }
</style>
