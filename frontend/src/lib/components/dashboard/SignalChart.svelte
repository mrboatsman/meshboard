<script lang="ts">
  interface Props {
    currentRssi?: number;
    currentSnr?: number;
  }

  let { currentRssi = -92, currentSnr = 9.0 }: Props = $props();
</script>

<div class="chart-card">
  <div class="chart-header">
    <span class="chart-label text-label-sm">SIGNAL STRENGTH (SNR/RSSI)</span>
    <div class="chart-values">
      <span class="value-rssi">{currentRssi} dBm</span>
      <span class="value-snr">{currentSnr.toFixed(1)} dB SNR</span>
    </div>
  </div>
  <div class="chart-area">
    <svg class="placeholder-line" viewBox="0 0 800 200" preserveAspectRatio="none">
      <polyline
        fill="none"
        stroke="var(--primary-container)"
        stroke-width="2"
        points="0,120 40,115 80,130 120,110 160,125 200,100 240,95 280,105 320,90 360,110 400,85 440,100 480,92 520,108 560,95 600,102 640,88 680,96 720,105 760,98 800,92"
      />
      <polyline
        fill="url(#gradient)"
        stroke="none"
        points="0,120 40,115 80,130 120,110 160,125 200,100 240,95 280,105 320,90 360,110 400,85 440,100 480,92 520,108 560,95 600,102 640,88 680,96 720,105 760,98 800,92 800,200 0,200"
      />
      <defs>
        <linearGradient id="gradient" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stop-color="var(--primary-container)" stop-opacity="0.3" />
          <stop offset="100%" stop-color="var(--primary-container)" stop-opacity="0" />
        </linearGradient>
      </defs>
    </svg>
    <span class="chart-pending text-label-sm">// UPLOT PENDING</span>
  </div>
</div>

<style>
  .chart-card {
    background: var(--surface-container-highest);
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-height: 280px;
  }

  .chart-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }

  .chart-label {
    color: var(--on-surface-variant);
  }

  .chart-values {
    display: flex;
    gap: var(--space-4);
    align-items: baseline;
  }

  .value-rssi {
    font-family: var(--font-mono);
    font-size: 28px;
    font-weight: 700;
    color: var(--primary-container);
    font-variant-numeric: tabular-nums lining-nums;
  }

  .value-snr {
    font-family: var(--font-mono);
    font-size: 14px;
    color: var(--on-surface-variant);
    font-variant-numeric: tabular-nums lining-nums;
  }

  .chart-area {
    flex: 1;
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 180px;
  }

  .placeholder-line {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }

  .chart-pending {
    position: relative;
    color: var(--on-surface-variant);
    opacity: 0.3;
    font-family: var(--font-mono);
  }
</style>
