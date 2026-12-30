<script lang="ts">
  import type { SignalLevel } from './b25-status';

  /**
   * Compact 4-bar BLE RSSI signal meter. Purely decorative — callers render the dBm text
   * alongside it for screen readers and exact signal comparison.
   */
  interface Props {
    level: SignalLevel;
  }

  let { level }: Props = $props();

  const tone = $derived(
    level >= 3 ? 'strong' : level === 2 ? 'fair' : level === 1 ? 'weak' : 'none',
  );
  const heights = [4, 7, 10, 13];
</script>

<svg
  class="bars"
  data-tone={tone}
  width="18"
  height="14"
  viewBox="0 0 18 14"
  fill="none"
  aria-hidden="true"
  focusable="false"
>
  {#each heights as h, idx (idx)}
    <rect x={idx * 4.5 + 0.5} y={14 - h} width="3" height={h} rx="1" class:on={idx < level} />
  {/each}
</svg>

<style>
  .bars {
    flex: 0 0 auto;
    display: block;
  }

  rect {
    fill: var(--divider);
    transition: fill var(--dur-short) var(--ease-standard);
  }

  .bars[data-tone='strong'] rect.on {
    fill: var(--live);
  }

  .bars[data-tone='fair'] rect.on {
    fill: var(--warning);
  }

  .bars[data-tone='weak'] rect.on {
    fill: var(--error);
  }
</style>
