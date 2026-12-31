<script lang="ts">
  // The whole panda, for the strip above the text. It takes its colours from the theme, as the head does.
  import PandaHead, { type Eyes, type Mouth } from './PandaHead.svelte';
  import { LOOKS, type Look, type LookName } from './lib/looks';
  import { TALL, WIDE, type Pose } from './lib/roam';

  let { pose, way = 1, ms = 1000, still = false, size = WIDE, look = 'round' }: {
    pose: Pose;
    /** 1 goes right, -1 goes left. */
    way?: 1 | -1;
    /** How long the pose lasts, for poses that tell a story once. */
    ms?: number;
    still?: boolean;
    size?: number;
    look?: LookName;
  } = $props();

  const l: Look = $derived(LOOKS[look]);
  const EYES: Partial<Record<Pose, Eyes>> = {
    nap: 'shut', bamboo: 'happy', full: 'happy', drink: 'happy', curl: 'shut', roll: 'shut', dizzy: 'dizzy', back: 'dizzy', nose: 'cross', inhale: 'shut', sneeze: 'shut',
    wave: 'happy', yawn: 'shut', read: 'down', booked: 'shut', music: 'happy', dance: 'happy', hoop: 'happy', gum: 'cross', pop: 'dizzy', boing: 'happy', banana: 'happy',
    slip: 'dizzy', hot: 'dizzy', hic: 'shut', scoot: 'happy',
  };
  const eyes = $derived(EYES[pose] ?? 'open');
  const onFours = $derived(['walk', 'run', 'leap', 'push', 'boing', 'dash', 'spin'].includes(pose));
  const gait = $derived(pose === 'push' ? 'walk' : pose === 'dash' || pose === 'spin' ? 'run' : pose === 'boing' ? 'leap' : null);
  const MOUTH: Partial<Record<Pose, Mouth>> = {
    inhale: 'wide', sneeze: 'wide', leap: 'wide', nap: 'calm', curl: 'calm', nose: 'calm', bamboo: 'calm', ramen: 'calm', drink: 'calm', watch: 'wide',
    yawn: 'wide', read: 'calm', booked: 'calm', gum: 'calm', pop: 'calm', banana: 'calm', chilli: 'calm', slip: 'wide', hot: 'tongue', dash: 'tongue', hic: 'wide', boing: 'wide',
  };
  const mouth = $derived(MOUTH[pose] ?? 'smile');
  const bowl = $derived(pose === 'ramen' || pose === 'drink');
  /** Both arms are up, in front of the head. */
  const cheers = $derived(pose === 'dance' || pose === 'yawn');
  /** It eats something it holds in its paw. */
  const snack = $derived(pose === 'bamboo' || pose === 'banana' || pose === 'chilli');

  // The sitting body follows from half its width and the height of the neck.
  const h = $derived(l.half);
  const n = $derived(l.neck);
  const trunk = $derived(`M30 ${n}C${30 + h * 0.64} ${n} ${30 + h} ${n + 6} ${30 + h} 37.500 ${30 + h} 43.500 ${30 + h * 0.64} 46 30 46S${30 - h} 43.500 ${30 - h} 37.500C${30 - h} ${n + 6} ${30 - h * 0.64} ${n} 30 ${n}Z`);
  const joint = (side: 'l' | 'r') => side === 'l' ? 30.8 - h : 29.2 + h;
  const shoulder = $derived(n + 3.5);
  /** How much higher the mouth is than on the round panda. Food goes there. */
  const up = $derived(l.chin - 31.1 + (0.75 - l.size) * 9.5);
  const place = (middle: number, chin: number, size: number) => `translate(${middle - 24 * size} ${chin - 42.5 * size}) scale(${size})`;
  const LONG = 'M22 17C33 17 39.500 22 39.500 30S33 41 22 41 5.500 38 5.500 30 11 17 22 17Z';
</script>

{#snippet arm(side: 'l' | 'r', lift = 12)}
  <g transform="rotate({side === 'l' ? lift : -lift} {joint(side)} {shoulder + 1})"><rect class="fur line arm {side}" x={joint(side) - 3.8} y={shoulder} width="7.600" height="11.500" rx="3.800" /></g>
{/snippet}
{#snippet ball()}
  <g class="ball"><circle class="rubber line" cx="58" cy="39.500" r="6" /><path class="stripe" d="M53 36.500Q58 40 63 36.500M53 42.500Q58 39 63 42.500" /></g>
{/snippet}

<svg class={[pose, gait, `is-${look}`, still && 'still']} style:--ms="{ms}ms" style:--way={way} style:--weight={l.weight} aria-hidden="true" width={size} height={(size * TALL) / WIDE} viewBox="0 0 60 48">
  <ellipse class="ground" cx="30" cy="46.300" rx="17" ry="1.700" />
  {#if onFours}
    <g transform={way < 0 ? 'translate(60 0) scale(-1 1)' : undefined}>
      {#if pose === 'push' || pose === 'boing'}{@render ball()}{/if}
      <g class="whirl"><g class="jump">
        <g class="fur line far"><rect class="leg b" x="12.500" y="35" width="8.500" height="11" rx="4.200" /><rect class="leg a" x="31" y="35" width="8.500" height="11" rx="4.200" /></g>
        <g transform="translate(22 41.500) scale({l.long.join(' ')}) translate(-22 -41.500)"><g class="trunk">
          <circle class="white line tail" cx="6.500" cy="26.500" r={look === 'cub' ? 4.2 : 3.3} />
          <path class="white" d={LONG} />
          <path class="shade" d="M5.700 32C6.500 38.500 12.500 41 22 41c5 0 9-1 12-2.800-9 .800-21-.200-28.300-6.200Z" />
          <path class="fur" d="M27.500 17.500C35 19 39.500 23 39.500 30c0 5.500-3 9-8.500 10.400C26.500 34 25.500 24.500 27.500 17.500Z" />
          <path class="outline" d={LONG} />
          {#if look === 'plush'}<path class="seam" d="M7.500 25Q15 20.500 26 20.500" />{/if}
        </g></g>
        <g class="fur line"><rect class="leg a" x="6.500" y="35" width="8.500" height="11" rx="4.200" /><rect class="leg b" x="25" y="35" width="8.500" height="11" rx="4.200" /></g>
        {#if look === 'cub'}<path class="scarf line" d="M27 26.500q-3.500 5.500-1.500 9.500l3.200-1.600 2 2.800q3-3.500 2.800-7.500Z" />{/if}
        <g class="nod"><g transform={place(42.3, l.chin + 0.6, l.size * 0.93)}><g class="turned"><PandaHead {look} {eyes} {mouth} /></g></g></g>
      </g></g>
    </g>
  {:else}
    {#if pose === 'hoop'}<path class="ring" d="M10 36.500A20 4.500 0 0 1 50 36.500" />{/if}
    <g class="body">
      <g class="trunk">
        <path class="white" d={trunk} />
        <path class="shade" d="M{30 + h} 37.500C{30 + h} 43.500 {30 + h * 0.64} 46 30 46c-4 0-7-.600-9.200-1.900C32 45 {30 + h * 0.8} 42.500 {30 + h} 37.500Z" />
        <path class="fur" d="M30 {n}C{30 + h * 0.6} {n} {30 + h * 0.9} {n + 4.2} {30 + h * 0.976} {n + 9.5}C{30 + h * 0.64} {n + 7.8} {30 + h * 0.32} {n + 7.2} 30 {n + 7.2}S{30 - h * 0.64} {n + 7.8} {30 - h * 0.976} {n + 9.5}C{30 - h * 0.9} {n + 4.2} {30 - h * 0.6} {n} 30 {n}Z" />
        <path class="outline" d={trunk} />
        {#if look === 'plush'}<path class="seam" d="M30 33.500V45" />
        {:else if look === 'belly'}<path class="navel" d="M28.900 39.500q1.100 1.200 2.200 0" />
        {:else if look === 'cub'}<path class="white fluff" d="M26 33l1.600 2.800 1.500-2 1.500 2.400 1.300-2.500 2 1.900.600-3" />{/if}
      </g>
      {#if !snack && !bowl && !['read', 'booked'].includes(pose)}
        {#if !cheers}{@render arm('l', pose === 'hoop' ? 100 : 12)}{/if}
        {#if !cheers && pose !== 'wave'}{@render arm('r', pose === 'hoop' ? 100 : 12)}{/if}
      {/if}
      <g class="foot l"><ellipse class="fur line" cx={31.5 - h} cy="41.800" rx="5.400" ry="4.500" /><ellipse class="pad" cx={30.2 - h} cy="42" rx="2.500" ry="2.700" /></g>
      <g class="foot r"><ellipse class="fur line" cx={28.5 + h} cy="41.800" rx="5.400" ry="4.500" /><ellipse class="pad" cx={29.8 + h} cy="42" rx="2.500" ry="2.700" /></g>
      {#if look === 'cub'}<path class="scarf line" d="M19.500 27.500Q30 36 40.500 27.500L41 31Q37.500 34.200 33.500 35L35 40.500 30.500 39.800 29.500 35.500Q23 35.300 19 31Z" />{/if}
      <g class="nod">
        <g transform={place(30, l.chin, l.size)}>
          <PandaHead {look} {eyes} {mouth} />
          {#if pose === 'music'}<path class="band" d="M3.500 24C1-3.500 47-3.500 44.500 24" /><g class="cups line"><rect x="-1.500" y="18.500" width="7.500" height="13" rx="3.500" /><rect x="42" y="18.500" width="7.500" height="13" rx="3.500" /></g>
          {:else if pose === 'booked'}<g transform="translate(24 8.500)"><path class="paper line" d="M-16 5L0-5.500 16 5 14.500 7.500 0-1.500-14.500 7.500Z" /><path class="cover line" d="M-18 4L0-8 18 4 16 6 0-5-16 6Z" /></g>
          {:else if pose === 'pop'}<path class="candy" d="M15 29q2-4 6-2.500 3-3 6 0 5-1.500 6 3 4 3 .500 6 .500 5-5 4.500-4 4-7.500.500-5 1.500-6-3.500-4-3 0-8Z" />{/if}
        </g>
        {#if pose === 'hot'}<g class="steam"><path d="M13 9q-3-2-1-4.500t-1.500-4.500M47 9q3-2 1-4.500t1.500-4.500" /></g>{/if}
        {#if pose === 'gum'}<g transform="translate(0 {up})"><circle class="candy bubblegum" cx="30" cy="26.500" r="9" /></g>{/if}
      </g>
      {#if cheers}{@render arm('l', 128)}{@render arm('r', 128)}
      {:else if pose === 'wave'}{@render arm('r', 128)}
      {:else if snack}
        {@render arm('l', -14)}
        <g transform="translate(0 {up})">
          <g class="cane">
            {#if pose === 'bamboo'}
              <path class="edge" d="M29.500 25.500L52 17.500" /><path class="leaf" d="M47.500 18.500c-.500-5.500 2-8.500 7-9.500.300 5-2 8.500-7 9.500ZM48.500 19c4.500-2 7.700-1 10.200 2.400-4.300 1.800-7.600 1-10.200-2.400Z" />
              <path class="stem" d="M29.500 25.500L52 17.500" /><path class="joint" d="M37 21.300l1 3M44.500 18.700l1 3" />
            {:else if pose === 'banana'}
              <path class="fruit line" d="M30 23.500C38 26 45 23 49.500 14.500l3 .800C51 25.500 41 31.500 30 28Z" />
            {:else}
              <path class="pepper line" d="M29.500 25.500C36 26.500 41 24 43.500 18.500l5.500 2.200C46 27.500 38 30 29.500 25.500Z" /><path class="twig" d="M46.200 19.600q.800-3 3.800-3.600" />
            {/if}
          </g>
          <rect class="fur line hold" x="37" y="20.500" width="7.600" height="13" rx="3.800" transform="rotate(8 41 32)" />
        </g>
      {:else if bowl}
        {#if pose === 'ramen'}
          <g transform="translate(0 {up})"><g class="slurp"><path class="noodle" d="M27.800 25c-1 3 1 5.500 0 9.500v5M30 25c1 3-1 6 0 9.500v5M32.200 25c-1 3.500 1 6 0 9.500v5" /></g></g>
        {/if}
        <g class="bowl">
          <path class="dish line" d="M19 34.500h22c0 6-3.800 10-7.500 11h-7C22.800 44.500 19 40.500 19 34.500Z" /><path class="rim" d="M20.600 38.300q9.400 3 18.800 0" />
          <ellipse class="soup line" cx="30" cy="34.500" rx="11" ry="2.100" />
          <g class="fur line"><rect x="15" y="33.500" width="7" height="8" rx="3.500" />{#if pose === 'drink'}<rect x="38" y="33.500" width="7" height="8" rx="3.500" />{/if}</g>
        </g>
        {#if pose === 'ramen'}
          <g transform="translate(0 {up})"><g class="sticks"><path d="M44 33.500L27 28M45 31L28 25.800" /><rect class="fur line" x="40" y="29" width="7.400" height="10.500" rx="3.700" /></g></g>
        {/if}
      {:else if pose === 'read'}
        <path class="cover line" d="M16.500 32.500L30 35 43.500 32.500V44L30 46.500 16.500 44Z" /><path class="paper line" d="M18 31.500Q25 30.500 30 34 35 30.500 42 31.500V42.500Q35 41.500 30 45 25 41.500 18 42.500Z" /><path class="print" d="M20.500 34.500q4-.300 7 1.500M20.500 37.500q4-.300 7 1.500M39.500 34.500q-4-.300-7 1.500M39.500 37.500q-4-.300-7 1.500" />
        <path class="paper line leafing" d="M30 34Q35 30.500 42 31.500V42.500Q35 41.500 30 45Z" />
        <g class="fur line"><rect x="13" y="35" width="7" height="8.500" rx="3.500" /><rect x="40" y="35" width="7" height="8.500" rx="3.500" /></g>
      {:else if pose === 'booked'}{@render arm('l', -6)}{@render arm('r', -6)}
      {:else if pose === 'nap'}<circle class="bubble" cx="36" cy={23.5 + up} r="4.200" />
      {:else if pose === 'dizzy'}<g class="stars">{#each [[16, 2.500], [30, -1.500], [44, 2.500]] as [cx, cy] (cx)}<path transform="translate({cx} {cy})" d="M0-2.400L.700-.700 2.400 0 .700.700 0 2.400-.700.700-2.400 0-.700-.700Z" />{/each}</g>
      {/if}
    </g>
    {#if pose === 'hoop'}<path class="ring" d="M10 36.500A20 4.500 0 0 0 50 36.500" />
    {:else if pose === 'music'}<g class="notes"><path d="M6 17v-7l4-1v6.500" /><circle cx="4.700" cy="17" r="1.700" /><circle cx="8.700" cy="15.600" r="1.700" /></g><g class="notes late"><path d="M54.500 14V6q.500 2 3 2.500" /><circle cx="53" cy="14" r="1.700" /></g>
    {:else if pose === 'sneeze'}<g class="puff" transform={way > 0 ? 'translate(60 0) scale(-1 1)' : undefined}><path d="M49 19l6-3M50 24h7M49 29l6 3" /></g>{/if}
  {/if}
</svg>

<style>
  svg { display: block; overflow: visible; flex: none; }
  .ground { fill: #000; opacity: 0.13; }
  .fur { fill: var(--panda-fur); }
  .white { fill: var(--panda-face); }
  .shade { fill: var(--panda-shade); }
  .line, .outline { stroke: var(--fur-edge); stroke-width: calc(1.3px * var(--weight)); stroke-linejoin: round; }
  .outline { fill: none; stroke: var(--edge); }
  svg { --edge: var(--panda-dark); --fur-edge: var(--panda-dark); }
  .is-plush { --edge: color-mix(in srgb, var(--panda-fur) 38%, var(--panda-shade)); --fur-edge: var(--panda-fur); }
  .is-plush .fur.line :is(rect), .is-plush rect.fur.line, .is-plush ellipse.fur.line { stroke: color-mix(in srgb, var(--panda-fur) 82%, var(--panda-face)); }
  .tail { stroke: var(--edge); }
  .seam { fill: none; stroke: var(--edge); stroke-width: 1; stroke-dasharray: 1.6 1.3; }
  .navel { fill: none; stroke: var(--edge); stroke-width: 1.2; stroke-linecap: round; }
  .fluff { stroke: none; }
  .scarf, .cups, .rubber, .cover { fill: var(--blue); }
  .band { fill: none; stroke: var(--panda-dark); stroke-width: 2.6; }
  .stripe { fill: none; stroke: #FFF; stroke-width: 1.3; }
  .paper { fill: #FFFDF6; }
  .print { fill: none; stroke: #A9A69C; stroke-width: 0.9; }
  .candy { fill: #F58FB4; stroke: #C95B86; stroke-width: 1; }
  .fruit { fill: #F7CE46; }
  .pepper { fill: #E0382E; }
  .twig { fill: none; stroke: var(--panda-leaf); stroke-width: 2; stroke-linecap: round; }
  .ring { fill: none; stroke: #EE8A2E; stroke-width: 2.4; stroke-linecap: round; }
  .steam path { fill: none; stroke: var(--mute); stroke-width: 1.4; stroke-linecap: round; }
  .notes { fill: var(--blue); }
  .notes path { fill: none; stroke: var(--blue); stroke-width: 1.2; }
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
  .arm { transform-box: fill-box; transform-origin: 50% 10%; }
  .full .arm { animation: pat 0.85s ease-in-out infinite; }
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
  /* Upside down, the ears would reach the text. */
  svg.back { translate: 0 -3px; }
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

  /* Greets the reader. */
  .wave .arm.r { animation: hello 0.6s ease-in-out infinite; }
  .wave .nod { transform: rotate(-5deg); }
  @keyframes hello { 0%, 100% { transform: rotate(16deg); } 50% { transform: rotate(-20deg); } }
  /* A yawn that lifts the whole panda. */
  .yawn .body { animation: yawn var(--ms) ease-in-out both; }
  .yawn .arm { animation: reach 0.5s ease-in-out infinite alternate; }
  @keyframes yawn { 0%, 100% { transform: scale(1.04, 0.92); } 40%, 70% { transform: scale(0.96, 1.06); } }
  @keyframes reach { from { transform: rotate(-3deg); } to { transform: rotate(3deg); } }

  .leafing { transform-origin: 30px 39px; animation: leafing 3.6s ease-in-out infinite; }
  .read .nod { animation: lines 1.8s ease-in-out infinite; }
  @keyframes leafing { 0%, 62% { transform: none; } 90%, 100% { transform: scaleX(-1); } }
  @keyframes lines { 0%, 100% { transform: translateY(0.8px) rotate(-2.500deg); } 50% { transform: translateY(0.8px) rotate(2.500deg); } }
  .booked .nod { animation: breathe 3.5s ease-in-out infinite; }

  .music .nod { animation: beat 0.7s ease-in-out infinite; }
  .music .foot.r { animation: kick 0.7s ease-in-out infinite; }
  .notes { animation: note 2.8s ease-out infinite; }
  .notes.late { animation-delay: -1.4s; }
  @keyframes beat { 0%, 100% { transform: rotate(-4deg); } 50% { transform: translateY(1.500px) rotate(4deg); } }
  @keyframes note { 0% { transform: translateY(6px); opacity: 0; } 30%, 60% { opacity: 1; } 100% { transform: translateY(-5px); opacity: 0; } }

  .dance .body { animation: groove 0.9s ease-in-out infinite; }
  .dance .nod { animation: beat 0.9s ease-in-out -0.45s infinite; }
  .dance .arm { animation: swing 0.9s ease-in-out infinite; }
  .dance .foot.l { animation: kick 0.9s ease-in-out infinite; }
  .dance .foot.r { animation: kick 0.9s ease-in-out -0.45s infinite; }
  @keyframes groove { 0%, 100% { transform: translateX(-3px) rotate(-6deg); } 25%, 75% { transform: scale(1.04, 0.95); } 50% { transform: translateX(3px) rotate(6deg); } }
  @keyframes swing { 0%, 100% { transform: rotate(-22deg); } 50% { transform: rotate(22deg); } }

  .hoop .trunk { animation: hips 0.8s ease-in-out infinite; }
  .hoop .nod { animation: hips 0.8s ease-in-out -0.4s infinite; }
  .ring { animation: ring 0.8s linear infinite; transform-origin: 30px 36.500px; }
  @keyframes hips { 0%, 100% { transform: translateX(-1.500px); } 50% { transform: translateX(1.500px); } }
  @keyframes ring { 0%, 100% { transform: translateX(3px) rotate(5deg); } 25% { transform: translateY(1px); } 50% { transform: translateX(-3px) rotate(-5deg); } 75% { transform: translateY(-1px); } }

  .bubblegum { transform-origin: 30px 24.500px; animation: blow var(--ms) ease-in-out both; }
  .gum .trunk { animation: chest var(--ms) ease-in-out both; }
  @keyframes blow { 0% { transform: scale(0); } 25% { transform: scale(0.45); } 32% { transform: scale(0.3); } 60% { transform: scale(0.9); } 68% { transform: scale(0.75); } 100% { transform: scale(1.35); } }
  .pop .body { animation: blast 0.5s ease-out; }
  .pop .nod { animation: reel 1.3s ease-in-out infinite; }

  .ball { transform-box: fill-box; transform-origin: 50% 50%; }
  .push .ball { animation: turn 1.2s linear infinite; }
  .push .nod { transform-origin: 38px 28px; animation: bob 1.1s ease-in-out infinite; }
  .boing .ball { animation: squeeze var(--ms) ease-in-out both; transform-origin: 50% 100%; }
  @keyframes turn { to { transform: rotate(360deg); } }
  @keyframes squeeze { 0%, 25% { transform: none; } 45% { transform: scale(1.4, 0.6); } 65%, 100% { transform: none; } }

  .slip .body { transform-origin: 30px 26px; animation: slip var(--ms) cubic-bezier(0.2, 0.6, 0.5, 1) both; }
  .slip .foot { animation: pedal 0.2s ease-in-out infinite; }
  .slip .arm { animation: swing 0.24s ease-in-out infinite; }
  @keyframes slip { 0% { transform: none; } 45% { transform: translateY(-5px) rotate(calc(var(--way) * -200deg)) scale(0.92); } 100% { transform: rotate(calc(var(--way) * -360deg)); } }

  /* The chilli was a bad idea. */
  :is(.hot, .dash) .nod { --panda-face: #F79078; --panda-shade: #E0604E; }
  .hot .body { animation: shiver 0.16s linear infinite; }
  .hot .arm { animation: swing 0.3s ease-in-out infinite; }
  .steam { animation: steam 0.8s ease-out infinite; }
  @keyframes shiver { 0%, 100% { transform: translateX(-0.6px); } 50% { transform: translateX(0.6px); } }
  @keyframes steam { 0% { transform: translateY(4px); opacity: 0; } 40% { opacity: 1; } 100% { transform: translateY(-2px); opacity: 0; } }

  .spin .whirl { transform-origin: 26px 40px; animation: whirl 0.8s linear infinite; }
  @keyframes whirl { 0%, 34%, 100% { transform: none; } 50%, 84% { transform: scaleX(-1); } }

  .scoot .body { animation: scoot 0.7s ease-in-out infinite; }
  .scoot .foot { animation: kick 0.7s ease-in-out infinite; }
  .scoot .arm { animation: swing 0.7s ease-in-out infinite; }
  @keyframes scoot { 0%, 100% { transform: scale(1.05, 0.93) rotate(calc(var(--way) * -6deg)); } 50% { transform: scale(0.95, 1.03) rotate(calc(var(--way) * 7deg)); } }

  .hic .body { animation: hic var(--ms) ease-out both; }
  @keyframes hic { 0% { transform: scale(1.08, 0.86); } 30% { transform: translateY(-5px) scale(0.95, 1.05); } 65% { transform: scale(1.06, 0.92); } 100% { transform: none; } }

  .still, .still :global(*) { animation: none !important; }
  .still.nap .nod { transform: translateY(2px) rotate(5deg); }
  .still .bubble { transform: scale(0.8); }
</style>
