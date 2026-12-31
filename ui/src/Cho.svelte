<script lang="ts">
  // The whole panda, for the strip above the text. It takes its colours from the theme, as the head does.
  import PandaHead, { type Eyes } from './PandaHead.svelte';
  import { TALL, WIDE, type Pose } from './lib/roam';

  let { pose, way = 1, ms = 1000, still = false, size = WIDE }: {
    pose: Pose;
    /** 1 goes right, -1 goes left. */
    way?: 1 | -1;
    /** How long the pose lasts, for poses that tell a story once. */
    ms?: number;
    still?: boolean;
    size?: number;
  } = $props();

  const EYES: Partial<Record<Pose, Eyes>> = {
    nap: 'shut', bamboo: 'happy', full: 'happy', drink: 'happy', curl: 'shut', roll: 'shut', dizzy: 'dizzy', back: 'dizzy', nose: 'cross', inhale: 'shut', sneeze: 'shut',
  };
  const eyes = $derived(EYES[pose] ?? 'open');
  const onFours = $derived(pose === 'walk' || pose === 'run' || pose === 'leap');
  const mouth = $derived(pose === 'inhale' || pose === 'sneeze' || pose === 'leap' ? 'wide' : 'smile');
</script>

<svg class={[pose, still && 'still']} style:--ms="{ms}ms" style:--way={way} aria-hidden="true" width={size} height={(size * TALL) / WIDE} viewBox="0 0 60 48">
  {#if onFours}
    <g transform={way < 0 ? 'translate(60 0) scale(-1 1)' : undefined}>
      <g class="jump">
        <g class="dark far"><rect class="leg b" x="15" y="33" width="7.5" height="13" rx="3.7" /><rect class="leg a" x="33" y="33" width="7.5" height="13" rx="3.7" /></g>
        <g class="trunk">
          <circle class="white line" cx="5.500" cy="27" r="3.200" />
          <path class="white line" d="M22 17.500c10 0 18 4 18 11.500s-7 11.500-18 11.500S4.500 37 4.500 29.500 12 17.500 22 17.500Z" />
          <path class="dark" d="M29 18c7 1.200 11.500 4.500 11.500 10.500 0 6.500-4 10-10.500 11.200-2.500-6-3-15-1-21.700Z" />
        </g>
        <g class="dark"><rect class="leg a" x="8" y="33" width="7.5" height="13" rx="3.7" /><rect class="leg b" x="28" y="33" width="7.5" height="13" rx="3.7" /></g>
        <g class="nod"><g transform="translate(30.500 5) scale(.58)"><g class="turned"><PandaHead {eyes} {mouth} /></g></g></g>
      </g>
    </g>
  {:else}
    <g class="body">
      <g class="trunk">
        <ellipse class="white line" cx="30" cy="34.500" rx="14.500" ry="11.500" />
        <path class="dark" d="M16.500 31c2-6 7-9 13.500-9s11.500 3 13.500 9c-3.500-2.600-8-3.600-13.500-3.600s-10 1-13.500 3.600Z" />
      </g>
      <g class="dark"><g class="foot l"><ellipse cx="20.500" cy="42.300" rx="5" ry="4.400" /><circle class="pad" cx="20.500" cy="42.600" r="1.900" /></g>
        <g class="foot r"><ellipse cx="39.500" cy="42.300" rx="5" ry="4.400" /><circle class="pad" cx="39.500" cy="42.600" r="1.900" /></g></g>
      {#if pose !== 'ramen' && pose !== 'drink' && pose !== 'bamboo'}
        <g class="dark"><rect class="arm l" x="14.500" y="28" width="7" height="12" rx="3.500" transform="rotate(14 18 28)" /><rect class="arm r" x="38.500" y="28" width="7" height="12" rx="3.500" transform="rotate(-14 42 28)" /></g>
      {/if}
      <g class="nod"><g transform="translate(15.600 .600) scale(.6)"><PandaHead {eyes} {mouth} /></g></g>
      {#if pose === 'bamboo'}
        <g class="cane">
          <path class="stem" d="M29 22L52 15.500" /><path class="joint" d="M37 17.900l1 3.500M45 15.700l1 3.500" />
          <path class="leaf" d="M47 16.500c0-5 2.500-7.500 7-8.500.300 4.500-2 7.800-7 8.500ZM48 17c4-1.500 7-.500 9.500 2.500-4 1.500-7 .700-9.500-2.500Z" />
        </g>
        <g class="dark"><rect class="hold" x="35" y="18" width="7" height="13" rx="3.500" transform="rotate(12 38 30)" /><rect class="arm l" x="17" y="27" width="7" height="11" rx="3.500" transform="rotate(-20 20 28)" /></g>
      {:else if pose === 'ramen' || pose === 'drink'}
        {#if pose === 'ramen'}
          <g class="slurp"><path class="noodle" d="M27.500 21.500c-1 4 1 7 0 13M30 21.500c1 4-1 8 0 13M32.500 21.500c-1 5 1 8 0 13" /></g>
        {/if}
        <g class="bowl">
          <path class="steam" d="M24 28c-1.500-2 1.500-3 0-5M37 28c-1.500-2 1.500-3 0-5" />
          <path class="dish" d="M19 33h22c0 6-4 10.500-8 11.500h-6C23 43.500 19 39 19 33Z" /><path class="rim" d="M20.500 36.500q9.500 3 19 0" />
          <ellipse class="soup" cx="30" cy="33" rx="11" ry="2.200" />
          <g class="dark"><rect x="15.500" y="33" width="6.500" height="8" rx="3.200" />{#if pose === 'drink'}<rect x="38" y="33" width="6.500" height="8" rx="3.200" />{/if}</g>
        </g>
        {#if pose === 'ramen'}
          <g class="sticks"><path d="M44 31L27 25.500M45 29L28 23" /><rect class="dark" x="40" y="27" width="7" height="10" rx="3.500" /></g>
        {/if}
      {:else if pose === 'nap'}<circle class="bubble" cx="35" cy="22" r="4" />
      {:else if pose === 'dizzy'}<g class="stars"><circle cx="18" cy="3" r="1.500" /><circle cx="30" cy="0" r="1.500" /><circle cx="42" cy="3" r="1.500" /></g>
      {/if}
    </g>
    {#if pose === 'sneeze'}<g class="puff" transform={way > 0 ? 'translate(60 0) scale(-1 1)' : undefined}><path d="M46 18l6-3M47 22h7M46 26l6 3" /></g>{/if}
  {/if}
</svg>

<style>
  svg { display: block; overflow: visible; flex: none; }
  .dark { fill: var(--panda-dark); }
  .white { fill: var(--panda-face); }
  .line { stroke: var(--panda-dark); stroke-width: 1; }
  .pad { fill: var(--panda-face); opacity: 0.55; }
  .far { opacity: 0.8; }
  .stem { stroke: var(--panda-leaf); stroke-width: 3; stroke-linecap: round; }
  .joint { stroke: var(--panda-face); stroke-width: 0.8; }
  .leaf { fill: var(--panda-leaf); }
  .noodle { fill: none; stroke: #E9B949; stroke-width: 1.5; stroke-linecap: round; }
  .soup { fill: #E9B949; }
  .dish { fill: #C8453B; }
  .rim { fill: none; stroke: #FFF; stroke-width: 1.2; }
  .steam { fill: none; stroke: var(--mute); stroke-width: 1; stroke-linecap: round; opacity: 0; }
  .sticks path { stroke: #A9743F; stroke-width: 1.300; stroke-linecap: round; }
  .bubble { fill: color-mix(in srgb, var(--panda-face) 65%, transparent); stroke: var(--panda-dark); stroke-width: 0.9; }
  .stars { fill: #E9B949; }
  .puff { fill: none; stroke: var(--mute); stroke-width: 1.200; stroke-linecap: round; }
  .turned :global(.face) { transform: translate(3.4px, 1px); }

  .body, .jump { transform-origin: 30px 46px; }
  .nod { transform-origin: 30px 26px; }
  .trunk { transform-origin: 30px 46px; }

  /* Four legs, each pair out of step with the other. */
  .leg { transform-box: fill-box; transform-origin: 50% 10%; animation: step 1.1s ease-in-out infinite; }
  .leg.b { animation-delay: -0.55s; }
  .walk .trunk { animation: sway 0.55s ease-in-out infinite; }
  .walk .nod { animation: bob 1.1s ease-in-out infinite; transform-origin: 34px 28px; }
  .run .leg { animation-duration: 0.42s; }
  .run .leg.b { animation-delay: -0.21s; }
  .run .jump { animation: bounce 0.42s ease-in-out infinite; }
  .run .nod { transform: rotate(-9deg); transform-origin: 38px 28px; }
  .leap .jump { animation: leap var(--ms) cubic-bezier(0.3, 0.1, 0.6, 1); }
  .leap .leg { animation: none; transform: rotate(-32deg); }
  .leap .leg.a { transform: rotate(34deg); }
  .leap .nod { transform: rotate(-14deg); transform-origin: 38px 28px; }
  @keyframes step { 0%, 100% { transform: rotate(20deg); } 50% { transform: rotate(-20deg); } }
  @keyframes sway { 0%, 100% { transform: none; } 50% { transform: translateY(-0.8px); } }
  @keyframes bob { 0%, 100% { transform: rotate(-2deg); } 50% { transform: rotate(4deg) translateY(0.6px); } }
  @keyframes bounce { 0%, 100% { transform: none; } 50% { transform: translateY(-2.5px); } }
  @keyframes leap { 0%, 100% { transform: none; } 12% { transform: scaleY(0.88); } 50% { transform: translateY(-6px) rotate(-10deg); } 88% { transform: scaleY(0.9); } }

  /* Sitting. It looks around once and blinks, and is then quite still, which saves battery. */
  .sit :global(.eyes), .watch :global(.eyes) { transform-origin: 24px 24.5px; animation: blink 3s; }
  .sit :global(.face) { animation: around 4.5s ease-in-out; }
  .watch .nod { transform: rotate(calc(var(--way) * 7deg)) translateY(-1px); }
  .watch :global(.face) { transform: translate(calc(var(--way) * 3.5px), -2.5px); }
  @keyframes blink { 0%, 94%, 100% { transform: none; } 97% { transform: scaleY(0.1); } }
  @keyframes around { 0%, 20%, 62%, 100% { transform: none; } 28%, 40% { transform: translate(-3px, 0.5px); } 46%, 56% { transform: translate(3px, 0.5px); } }

  /* Munches the cane from the end, bite by bite. */
  .cane { animation: eat var(--ms) linear; }
  .bamboo .nod, .hold { animation: munch 0.6s ease-in-out infinite; }
  .hold { transform-box: fill-box; transform-origin: 50% 90%; }
  .bamboo .foot { animation: kick 1.8s ease-in-out infinite; }
  .bamboo .foot.r { animation-delay: -0.9s; }
  @keyframes eat { 0%, 14% { transform: none; clip-path: inset(-20px -20px -20px 0); } 20%, 34% { transform: translate(-4px, 1.1px); clip-path: inset(-20px -20px -20px 4px); } 40%, 54% { transform: translate(-8px, 2.2px); clip-path: inset(-20px -20px -20px 8px); } 60%, 76% { transform: translate(-12px, 3.3px); clip-path: inset(-20px -20px -20px 12px); } 82%, 92% { transform: translate(-17px, 4.6px); clip-path: inset(-20px -20px -20px 17px); } 100% { transform: translate(-24px, 6.600px); clip-path: inset(-20px -20px -20px 24px); } }
  @keyframes munch { 0%, 100% { transform: none; } 50% { transform: translateY(1.1px) rotate(1.500deg); } }
  .foot { transform-box: fill-box; transform-origin: 50% 90%; }
  @keyframes kick { 0%, 100% { transform: none; } 50% { transform: rotate(14deg) translateY(-1px); } }

  /* Three slurps, then the rest straight from the bowl. */
  .slurp { transform-origin: 30px 21.5px; animation: slurp 3s ease-in infinite; }
  .sticks { transform-origin: 46px 34px; animation: sticks 3s ease-in-out infinite; }
  .ramen .nod { animation: lean 3s ease-in-out infinite; }
  .steam { animation: steam 2.4s ease-out infinite; }
  @keyframes slurp { 0%, 12% { transform: translateY(12px) scaleY(0.05); } 30%, 38% { transform: none; } 66%, 100% { transform: scaleY(0.02); } }
  @keyframes sticks { 0%, 12%, 80%, 100% { transform: rotate(-16deg); } 30%, 60% { transform: none; } }
  @keyframes lean { 0%, 12%, 100% { transform: none; } 30%, 60% { transform: translateY(1.4px); } 36%, 48% { transform: translateY(1.8px) scale(1.05, 0.98); } 42%, 54% { transform: translateY(1.200px) scale(1.01, 1); } 78% { transform: scale(1.06, 0.97); } }
  @keyframes steam { 0% { opacity: 0; transform: translateY(2px); } 40% { opacity: 0.8; } 100% { opacity: 0; transform: translateY(-5px); } }
  .drink .bowl { transform-origin: 30px 33px; animation: drink var(--ms) ease-in-out; }
  .drink .steam { display: none; }
  .drink .nod { animation: tilt var(--ms) ease-in-out; }
  @keyframes drink { 0%, 100% { transform: none; } 22%, 76% { transform: translateY(-13px) scaleY(0.92) rotate(-7deg); } 48% { transform: translateY(-14px) scaleY(0.92) rotate(5deg); } }
  @keyframes tilt { 0%, 100% { transform: none; } 22%, 76% { transform: translateY(-1.500px) scaleY(0.96); } }
  /* Full. It pats its belly. */
  .full .trunk { animation: puffed 1.7s ease-in-out infinite; }
  .full .arm { transform-box: fill-box; transform-origin: 50% 10%; animation: pat 0.85s ease-in-out infinite; }
  .full .arm.r { animation-name: pat-r; }
  @keyframes puffed { 0%, 100% { transform: scaleX(1.07); } 50% { transform: scale(1.1, 1.03); } }
  @keyframes pat { 0%, 100% { transform: rotate(-32deg); } 50% { transform: rotate(-56deg); } }
  @keyframes pat-r { 0%, 100% { transform: rotate(32deg); } 50% { transform: rotate(56deg); } }

  /* Makes itself round, rolls, and lies there with its feet in the air. */
  :is(.curl, .roll, .sneeze) .nod { transform: translateY(6px); }
  :is(.curl, .roll) .foot { transform: translateY(-3px); }
  .curl .body { animation: tuck var(--ms) ease-in-out; }
  .roll .body { transform-origin: 30px 28px; transform-box: view-box; animation: roll var(--ms) cubic-bezier(0.35, 0.05, 0.6, 1); }
  @keyframes tuck { 0% { transform: translateY(-3px); } 40%, 70% { transform: scale(1.06, 0.9); } 100% { transform: rotate(calc(var(--way) * 12deg)); } }
  @keyframes roll { from { transform: none; } to { transform: rotate(calc(var(--way) * var(--turns, 1) * 360deg)); } }
  .back .body { transform-origin: 30px 24px; animation: rock var(--ms) ease-in-out both; }
  .back .foot { animation: pedal 0.5s ease-in-out infinite; }
  .back .foot.r { animation-delay: -0.25s; }
  @keyframes pedal { 0%, 100% { transform: translateY(1px); } 50% { transform: translateY(-3px) rotate(16deg); } }
  @keyframes rock { 0% { transform: none; } 14%, 30% { transform: rotate(calc(var(--way) * 180deg)); } 42% { transform: rotate(calc(var(--way) * 164deg)); } 56% { transform: rotate(calc(var(--way) * 198deg)); } 70% { transform: rotate(calc(var(--way) * 156deg)); } 82% { transform: rotate(calc(var(--way) * 206deg)); } 100% { transform: rotate(calc(var(--way) * 360deg)); } }
  .dizzy .nod { animation: reel 1.3s linear infinite; }
  .stars { animation: orbit 1.3s ease-in-out infinite; transform-origin: 30px 3px; }
  @keyframes reel { 0%, 100% { transform: rotate(-7deg); } 50% { transform: rotate(7deg); } }
  @keyframes orbit { 0%, 100% { transform: translateX(-5px); } 50% { transform: translateX(5px) translateY(1.500px); } }

  .nap .nod { animation: breathe 3.5s ease-in-out infinite; }
  .bubble { transform-origin: 31px 20px; animation: bubble 3.5s ease-in-out infinite; }
  @keyframes breathe { 0%, 100% { transform: translateY(2.400px) rotate(5deg); } 50% { transform: translateY(1.200px) rotate(4deg); } }
  @keyframes bubble { 0%, 100% { transform: scale(0.25); } 50% { transform: scale(1.1); } }

  .nose .nod { transform: translateY(0.5px); }
  .inhale .nod { animation: ah var(--ms) ease-in-out both; }
  .inhale .trunk { animation: chest var(--ms) ease-in-out both; }
  @keyframes ah { 0%, 100% { transform: none; } 22% { transform: translateY(-1.500px) rotate(-4deg); } 34% { transform: translateY(-0.500px); } 58% { transform: translateY(-2.200px) rotate(4deg); } 68% { transform: translateY(-1px); } 94% { transform: translateY(-3px) scaleY(1.05); } }
  @keyframes chest { 0%, 100% { transform: none; } 94% { transform: scale(1.06, 1.05); } }
  .sneeze .body { animation: blast var(--ms) cubic-bezier(0.2, 0.7, 0.4, 1); }
  .puff { animation: puff var(--ms) ease-out both; }
  @keyframes blast { 0% { transform: scale(1.1, 0.8); } 30% { transform: translateY(-4px) rotate(calc(var(--way) * 16deg)); } 100% { transform: none; } }
  @keyframes puff { 0% { opacity: 1; } 60%, 100% { opacity: 0; } }

  .still, .still :global(*) { animation: none !important; }
  .still.nap .nod { transform: translateY(2px) rotate(5deg); }
  .still .bubble { display: none; }
</style>
