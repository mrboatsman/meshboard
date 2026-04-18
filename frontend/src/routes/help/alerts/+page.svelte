<script lang="ts">
  import Panel from '$lib/components/hud/Panel.svelte';
</script>

<section class="help">
  <Panel title="ALERTS.HELP" idx="01" sub="DEFINITIONS & THRESHOLDS">
    <p class="lede">
      Alerts are derived client-side from live mesh state on every dashboard render.
      Nothing is persisted — when a node recovers, its alert disappears.
    </p>

    <h3>RULES</h3>
    <table class="rules">
      <thead>
        <tr><th>LEVEL</th><th>TONE</th><th>CONDITION</th><th>MESSAGE</th></tr>
      </thead>
      <tbody>
        <tr>
          <td><span class="lv alert">WARN</span></td>
          <td class="tone alert">alert</td>
          <td>last_heard age &gt; 30 min AND &lt; 6 h</td>
          <td>{`{short_name} offline {age}m`}</td>
        </tr>
        <tr>
          <td><span class="lv alert">WARN</span></td>
          <td class="tone alert">alert</td>
          <td>node.snr &lt; −5 dB</td>
          <td>{`{short_name} SNR {value} dB`}</td>
        </tr>
        <tr>
          <td><span class="lv critical">CRIT</span></td>
          <td class="tone critical">critical</td>
          <td>latest battery_level telemetry &lt; 30%</td>
          <td>{`Battery low: {short_name} {pct}%`}</td>
        </tr>
      </tbody>
    </table>

    <h3>NOTES</h3>
    <ul>
      <li>Nodes silent &gt; 6 h drop off the WARN list to avoid stale noise.</li>
      <li>Alert panel caps display at <code>6</code> entries.</li>
      <li>Panel sub-label "LAST 4H" is decorative — rules use the thresholds above, not a rolling window.</li>
      <li>Timestamps come from <code>last_heard</code> (offline/SNR) or <code>server_time</code> (battery).</li>
    </ul>

    <h3>TONE LEGEND</h3>
    <div class="legend">
      <span class="chip alert">ALERT</span> amber — warning, degraded
      <br />
      <span class="chip critical">CRITICAL</span> red — immediate attention
      <br />
      <span class="chip accent2">ACCENT2</span> blue — informational (reserved)
    </div>

    <h3>SOURCE</h3>
    <p class="src">
      <code>frontend/src/routes/+page.svelte</code> — <code>alerts</code> $derived block.
    </p>
  </Panel>
</section>

<style>
  .help {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 12px;
    background: var(--bg);
  }

  .lede {
    font-family: var(--font-body);
    font-size: 13px;
    color: var(--text);
    line-height: 1.55;
    margin: 0 0 14px;
  }

  h3 {
    font-family: var(--font-mono);
    font-size: 11px;
    letter-spacing: 2px;
    color: var(--accent);
    margin: 18px 0 8px;
    font-weight: 600;
  }

  .rules {
    width: 100%;
    border-collapse: collapse;
    font-family: var(--font-mono);
    font-size: 11px;
  }
  .rules th {
    text-align: left;
    font-size: 9px;
    letter-spacing: 1.5px;
    color: var(--text-mute);
    padding: 6px 8px;
    border-bottom: 1px solid var(--border);
    font-weight: 600;
  }
  .rules td {
    padding: 6px 8px;
    color: var(--text);
    border-bottom: 1px dashed var(--border);
    vertical-align: top;
  }

  .lv {
    font-weight: 700;
    letter-spacing: 1px;
  }
  .lv.alert { color: var(--alert); }
  .lv.critical { color: var(--critical); }

  .tone { letter-spacing: 1px; }
  .tone.alert { color: var(--alert); }
  .tone.critical { color: var(--critical); }

  ul {
    font-family: var(--font-body);
    font-size: 12px;
    color: var(--text);
    line-height: 1.6;
    padding-left: 18px;
    margin: 0;
  }

  code {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--accent-2);
    background: var(--panel-hi);
    padding: 1px 4px;
  }

  .legend {
    font-family: var(--font-body);
    font-size: 12px;
    line-height: 1.9;
    color: var(--text);
  }
  .chip {
    display: inline-block;
    padding: 2px 8px;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1.5px;
    margin-right: 6px;
    border: 1px solid currentColor;
  }
  .chip.alert { color: var(--alert); }
  .chip.critical { color: var(--critical); }
  .chip.accent2 { color: var(--accent-2); }

  .src {
    font-family: var(--font-body);
    font-size: 12px;
    color: var(--text-dim);
    margin: 0;
  }
</style>
