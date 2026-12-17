<script lang="ts">
  import type { Equipment } from './equipment-panel';
  let { kind }: { kind: Equipment } = $props();
  const uid = $props.id();
  const face = 'url(#' + uid + 'face)';
  const rim = 'url(#' + uid + 'rim)';
</script>

<svg aria-hidden="true" viewBox="0 0 280 100" fill="none">
  <defs>
    <linearGradient id={uid + 'face'} x1="0" y1="0" x2="0.12" y2="1">
      <stop stop-color="#526376" /><stop offset=".13" stop-color="#293745" /><stop
        offset=".65"
        stop-color="#15202c"
      /><stop offset="1" stop-color="#080f18" />
    </linearGradient>
    <linearGradient id={uid + 'rim'} x2=".85" y2=".65">
      <stop stop-color="#f3ffff" /><stop offset=".25" stop-color="#72869c" /><stop
        offset=".62"
        stop-color="#263548"
      /><stop offset="1" stop-color="#8c9fb6" />
    </linearGradient>
    <radialGradient id={uid + 'lens'}>
      <stop stop-color="#e7ffff" /><stop offset=".23" stop-color="#63e0ff" /><stop
        offset=".57"
        stop-color="#0576ac"
      /><stop offset=".83" stop-color="#332c6e" /><stop offset="1" stop-color="#090f1a" />
    </radialGradient>
  </defs>

  <ellipse cx="140" cy="89" rx="117" ry="6" fill="#000" opacity=".3" />
  {#if kind === 'receiver'}
    <path d="M36 76h25v13H36zm183 0h25v13h-25z" fill="#060c16" />
    <path d="M12 20 28 8h224l16 12" fill="#3f5164" />
    {#each Array(27).keys() as i (i)}<path
        d={'M' + (40 + i * 7.6) + ' 11v6'}
        stroke="#172334"
        stroke-width="3"
      />{/each}
    <rect x="12" y="20" width="256" height="63" rx="4" fill={face} stroke="#738294" />
    <rect x="64" y="28" width="152" height="29" rx="2" fill="#060d15" />
    {#each [3, 5, 9, 6, 10, 13, 8, 4, 10, 5, 8, 12, 16, 11, 7, 3, 7, 3] as h, i (i)}
      <path d={'M' + (104 + i * 4.25) + ' 49v-' + h} stroke="#70eaff" stroke-width="2" />
    {/each}
    <path d="M75 34h18m-18 4h11m105 2h15m-15 4h10" stroke="#42839d" stroke-width="2" />
    {#each [40, 240] as x (x)}
      <circle cx={x} cy="50" r="20" fill="#050812" />
      <circle cx={x} cy="49" r="18" fill={rim} /><circle
        cx={x}
        cy="49"
        r="15.5"
        fill={face}
        stroke="#091420"
      />
      <path d={'M' + (x - 8) + ' 37l3 5'} stroke="#b7eaff" stroke-width="2" />
    {/each}
    <circle cx="24" cy="73" r="2" fill="#79f7d9" />
    <path d="M64 67h152" stroke="#07101a" stroke-width="6" />
    {#each Array(10).keys() as i (i)}<path
        d={'M' + (65 + i * 15.3) + ' 66h12'}
        stroke="#657487"
        stroke-width="3"
      />{/each}
    <path d="M105 76h70" stroke="#394759" stroke-width="2" />
  {:else if kind === 'projector'}
    <path d="M36 35 55 13h170l19 22" fill="#c4d3e0" />
    <rect x="36" y="30" width="208" height="55" rx="14" fill={rim} />
    {#each Array(16).keys() as i (i)}<rect
        x={49 + 6 * i}
        y="43"
        width="4"
        height="28"
        rx="2"
        fill="#1c293a"
      />{/each}
    <circle cx="198" cy="56" r="33" fill={face} stroke={rim} stroke-width="3" /><circle
      cx="198"
      cy="56"
      r="22"
      fill={'url(#' + uid + 'lens)'}
    /><circle cx="190" cy="48" r="5" fill="#fff" opacity=".5" />
  {:else if kind === 'display'}
    <path d="M140 70v18m-37 0h74" stroke={rim} stroke-width="6" />
    <rect x="56" y="6" width="168" height="75" rx="4" fill={face} stroke={rim} stroke-width="3" />
    <path d="M60 76 113 31 167 76M138 76l44-38 38 30v8" fill="#4080a3" /><circle
      cx="169"
      cy="27"
      r="12"
      fill="#ffe8bb"
    />
  {:else if kind === 'other'}
    <rect x="108" y="3" width="64" height="91" rx="14" fill={face} stroke={rim} stroke-width="2" />
    <circle cx="140" cy="39" r="20" fill="#1d2c3d" stroke={rim} stroke-width="3" /><circle
      cx="140"
      cy="39"
      r="9"
      fill="#74cdeb"
    />
    <path
      d="M121 70h15m8 0h15m-38 10h15m8 0h15"
      stroke="#697e95"
      stroke-width="5"
      stroke-linecap="round"
    />
  {:else}
    <path d="M24 54 50 24h180l26 30" fill="#455569" />
    <rect x="24" y="52" width="232" height="33" rx="5" fill={face} stroke={rim} />
    <rect x="45" y="62" width="137" height="8" rx="3" fill="#07101a" />
    <path d="M60 66h73" stroke="#34475e" stroke-width="2" /><circle
      cx="233"
      cy="68"
      r="7"
      fill="#1a2633"
      stroke="#6fdffc"
      stroke-width="2"
    />
    {#if kind === 'console'}<path d="M164 30h46l11 12h-46z" fill="#1a2633" />{/if}
    {#if kind === 'disc'}<ellipse cx="127" cy="38" rx="40" ry="10" fill={rim} /><ellipse
        cx="127"
        cy="38"
        rx="9"
        ry="3"
        fill="#3c4b62"
      />{/if}
  {/if}
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    height: auto;
  }
</style>
