<script lang="ts">
  // The whole panda, for the strip above the text. It takes its colours from the theme, as the head does.
  import PandaHead, { type Eyes, type Mouth } from './PandaHead.svelte';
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
  const MOUTH: Partial<Record<Pose, Mouth>> = {
    inhale: 'wide', sneeze: 'wide', leap: 'wide', nap: 'calm', curl: 'calm', nose: 'calm', bamboo: 'calm', ramen: 'calm', drink: 'calm', watch: 'wide',
  };
  const mouth = $derived(MOUTH[pose] ?? 'smile');
  /** Its paws are busy with food. */
  const holds = $derived(pose === 'bamboo' || pose === 'ramen' || pose === 'drink');
</script>

<svg class={[pose, still && 'still']} style:--ms="{ms}ms" style:--way={way} aria-hidden="true" width={size} height={(size * TALL) / WIDE} viewBox="0 0 60 48">
  <ellipse class="ground" cx="30" cy="46.300" rx="17" ry="1.700" />
  {#if onFours}
    <g transform={way < 0 ? 'translate(60 0) scale(-1 1)' : undefined}>
      <g class="jump">
        <g class="fur line far"><rect class="leg b" x="12.500" y="35" width="8.500" height="11" rx="4.200" /><rect class="leg a" x="31" y="35" width="8.500" height="11" rx="4.200" /></g>
        <g class="trunk">
          <circle class="white line" cx="6.500" cy="26.500" r="3.300" />
          <path class="white" d="M22 17C33 17 39.500 22 39.500 30S33 41 22 41 5.500 38 5.500 30 11 17 22 17Z" />
          <path class="shade" d="M5.700 32C6.500 38.500 12.500 41 22 41c5 0 9-1 12-2.800-9 .800-21-.200-28.300-6.200Z" />
          <path class="fur" d="M27.500 17.500C35 19 39.500 23 39.500 30c0 5.500-3 9-8.500 10.400C26.500 34 25.500 24.500 27.500 17.500Z" />
          <path class="outline" d="M22 17C33 17 39.500 22 39.500 30S33 41 22 41 5.500 38 5.500 30 11 17 22 17Z" />
        </g>
        <g class="fur line"><rect class="leg a" x="6.500" y="35" width="8.500" height="11" rx="4.200" /><rect class="leg b" x="25" y="35" width="8.500" height="11" rx="4.200" /></g>
        <g class="nod"><g transform="translate(25.500 1.500) scale(.7)"><g class="turned"><PandaHead {eyes} {mouth} /></g></g></g>
      </g>
    </g>
  {:else}
    <g class="body">
      <g class="trunk">
        <path class="white" d="M30 25C38 25 42.500 31 42.500 37.500 42.500 43.500 38 46 30 46S17.500 43.500 17.500 37.500C17.500 31 22 25 30 25Z" />
        <path class="shade" d="M42.500 37.500C42.500 43.500 38 46 30 46c-4 0-7-.600-9.200-1.900C32 45 40 42.500 42.500 37.500Z" />
        <path class="fur" d="M30 25c7 0 11 4.200 12.200 9.500C38 32.800 34 32.200 30 32.200s-8 .600-12.200 2.300C19 29.200 23 25 30 25Z" />
        <path class="outline" d="M30 25C38 25 42.500 31 42.500 37.500 42.500 43.500 38 46 30 46S17.500 43.500 17.500 37.500C17.500 31 22 25 30 25Z" />
      </g>
      {#if !holds}
        <g class="fur line"><rect class="arm l" x="14.500" y="28.500" width="7.600" height="11.500" rx="3.800" transform="rotate(12 18 29)" /><rect class="arm r" x="37.900" y="28.500" width="7.600" height="11.500" rx="3.800" transform="rotate(-12 42 29)" /></g>
      {/if}
      <g class="foot l"><ellipse class="fur line" cx="19" cy="41.800" rx="5.400" ry="4.500" /><ellipse class="pad" cx="17.700" cy="42" rx="2.500" ry="2.700" /></g>
      <g class="foot r"><ellipse class="fur line" cx="41" cy="41.800" rx="5.400" ry="4.500" /><ellipse class="pad" cx="42.300" cy="42" rx="2.500" ry="2.700" /></g>
      <g class="nod"><g transform="translate(12 -.800) scale(.75)"><PandaHead {eyes} {mouth} /></g></g>
      {#if pose === 'bamboo'}
        <rect class="fur line arm l" x="15" y="28.500" width="7.600" height="11" rx="3.800" transform="rotate(-14 19 29)" />
        <g class="cane">
          <path class="edge" d="M29.500 25.500L52 17.500" /><path class="leaf" d="M47.500 18.500c-.500-5.500 2-8.500 7-9.500.300 5-2 8.500-7 9.500ZM48.500 19c4.500-2 7.700-1 10.200 2.400-4.300 1.800-7.600 1-10.200-2.400Z" />
          <path class="stem" d="M29.500 25.500L52 17.500" /><path class="joint" d="M37 21.300l1 3M44.500 18.700l1 3" />
        </g>
        <rect class="fur line hold" x="37" y="20.500" width="7.600" height="13" rx="3.800" transform="rotate(8 41 32)" />
      {:else if holds}
        {#if pose === 'ramen'}
          <g class="slurp"><path class="noodle" d="M27.800 25c-1 3 1 5.500 0 9.500M30 25c1 3-1 6 0 9.500M32.200 25c-1 3.500 1 6 0 9.500" /></g>
        {/if}
        <g class="bowl">
          <path class="dish line" d="M19 34.500h22c0 6-3.800 10-7.500 11h-7C22.800 44.500 19 40.500 19 34.500Z" /><path class="rim" d="M20.600 38.300q9.400 3 18.800 0" />
          <ellipse class="soup line" cx="30" cy="34.500" rx="11" ry="2.100" />
          <g class="fur line"><rect x="15" y="33.500" width="7" height="8" rx="3.500" />{#if pose === 'drink'}<rect x="38" y="33.500" width="7" height="8" rx="3.500" />{/if}</g>
        </g>
        {#if pose === 'ramen'}
          <g class="sticks"><path d="M44 33.500L27 28M45 31L28 25.800" /><rect class="fur line" x="40" y="29" width="7.400" height="10.500" rx="3.700" /></g>
        {/if}
      {:else if pose === 'nap'}<circle class="bubble" cx="36" cy="23.500" r="4.200" />
      {:else if pose === 'dizzy'}<g class="stars">{#each [[16, 2.500], [30, -1.500], [44, 2.500]] as [cx, cy] (cx)}<path transform="translate({cx} {cy})" d="M0-2.400L.700-.700 2.400 0 .700.700 0 2.400-.700.700-2.400 0-.700-.700Z" />{/each}</g>
      {/if}
    </g>
    {#if pose === 'sneeze'}<g class="puff" transform={way > 0 ? 'translate(60 0) scale(-1 1)' : undefined}><path d="M49 19l6-3M50 24h7M49 29l6 3" /></g>{/if}
  {/if}
</svg>

<style>
  svg { display: block; overflow: visible; flex: none; }
  .ground { fill: #000; opacity: 0.13; }
  .fur { fill: var(--panda-fur); }
  .white { fill: var(--panda-face); }
  .shade { fill: var(--panda-shade); }
  .line, .outline { stroke: var(--panda-dark); stroke-width: 1.3; stroke-linejoin: round; }
  .outline { fill: none; }
  .pad { fill: var(--panda-face); }
  .edge { stroke: var(--panda-dark); stroke-width: 5.6; stroke-linecap: round; }
  .stem { stroke: var(--panda-leaf); stroke-width: 3; stroke-linecap: round; }
  .joint { stroke: var(--panda-dark); stroke-width: 0.9; }
  .leaf { fill: var(--panda-leaf); stroke: var(--panda-dark); stroke-width: 1.1; stroke-linejoin: round; }
  .noodle { fill: none; stroke: #F2BE45; stroke-width: 1.5; stroke-linecap: round; }
  .soup { fill: #F2BE45; }
  .dish { fill: #E0483E; }
  .rim { fill: none; stroke: #FFF; stroke-width: 1.4; }
  .sticks path { stroke: #B57B42; stroke-width: 1.5; stroke-linecap: round; }
  .bubble { fill: color-mix(in srgb, var(--panda-face) 65%, transparent); stroke: var(--panda-dark); stroke-width: 1; }
  .stars { fill: #F2BE45; }
  .puff { fill: none; stroke: var(--mute); stroke-width: 1.4; stroke-linecap: round; }
  .turned :global(.face) { transform: translate(3.6px, 0.8px); }

  .body, .jump { transform-origin: 30px 46px; }
  .nod { transform-origin: 30px 29px; }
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
  .slurp { transform-origin: 30px 25px; animation: slurp 3s ease-in infinite; }
  .sticks { transform-origin: 46px 36px; animation: sticks 3s ease-in-out infinite; }
  .ramen .nod { animation: lean 3s ease-in-out infinite; }
  @keyframes slurp { 0%, 12% { transform: translateY(9.5px) scaleY(0.05); } 30%, 38% { transform: none; } 66%, 100% { transform: scaleY(0.02); } }
  @keyframes sticks { 0%, 12%, 80%, 100% { transform: rotate(-16deg); } 30%, 60% { transform: none; } }
  @keyframes lean { 0%, 12%, 100% { transform: none; } 30%, 60% { transform: translateY(1.4px); } 36%, 48% { transform: translateY(1.8px) scale(1.05, 0.98); } 42%, 54% { transform: translateY(1.200px) scale(1.01, 1); } 78% { transform: scale(1.06, 0.97); } }
  .drink .bowl { transform-origin: 30px 35px; animation: drink var(--ms) ease-in-out; }
  .drink .nod { animation: tilt var(--ms) ease-in-out; }
  @keyframes drink { 0%, 100% { transform: none; } 22%, 76% { transform: translateY(-11px) scaleY(0.92) rotate(-7deg); } 48% { transform: translateY(-12px) scaleY(0.92) rotate(5deg); } }
  @keyframes tilt { 0%, 100% { transform: none; } 22%, 76% { transform: translateY(-1.500px) scaleY(0.96); } }
  /* Full. It pats its belly. */
  .full .trunk { animation: puffed 1.7s ease-in-out infinite; }
  .full .arm { transform-box: fill-box; transform-origin: 50% 10%; animation: pat 0.85s ease-in-out infinite; }
  .full .arm.r { animation-name: pat-r; }
  @keyframes puffed { 0%, 100% { transform: scaleX(1.07); } 50% { transform: scale(1.1, 1.03); } }
  @keyframes pat { 0%, 100% { transform: rotate(-32deg); } 50% { transform: rotate(-56deg); } }
  @keyframes pat-r { 0%, 100% { transform: rotate(32deg); } 50% { transform: rotate(56deg); } }

  /* Makes itself round, rolls, and lies there with its feet in the air. */
  :is(.curl, .roll, .sneeze) .nod { transform: translateY(4px); }
  :is(.curl, .roll) .foot { transform: translateY(-3px); }
  .curl .body { animation: tuck var(--ms) ease-in-out; }
  .roll .body { transform-origin: 30px 25px; transform-box: view-box; animation: roll var(--ms) cubic-bezier(0.35, 0.05, 0.6, 1); }
  @keyframes tuck { 0% { transform: translateY(-3px); } 40%, 70% { transform: scale(1.06, 0.9); } 100% { transform: rotate(calc(var(--way) * 12deg)); } }
  @keyframes roll { from { transform: rotate(0deg) scale(0.9); } to { transform: rotate(calc(var(--way) * var(--turns, 1) * 360deg)) scale(0.9); } }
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
  .bubble { transform-origin: 31.5px 21.5px; animation: bubble 3.5s ease-in-out infinite; }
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
  .still .bubble { transform: scale(0.8); }
</style>
