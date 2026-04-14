<script lang="ts">
  import { getConnection, getMap, getWs } from '$lib/stores/context';
  import Button from '$lib/components/shared/Button.svelte';

  import { onMount, onDestroy } from 'svelte';

  const API_BASE = '';
  const connection = getConnection();
  const mapState = getMap();
  const ws = getWs();

  let pin = $state('');
  let selectedDeviceId = $state<string | null>(null);

  // Auto-traceroute settings
  let tracerouteEnabled = $state(true);
  let tracerouteSaving = $state(false);
  let tracerouteSaved = $state(false);

  // IRC settings
  let ircEnabled = $state(true);
  let ircPort = $state(6667);
  let ircSaving = $state(false);
  let ircSaved = $state(false);
  let ircError = $state<string | null>(null);

  // TCP proxy (Meshtastic stream protocol) settings
  let tcpProxyEnabled = $state(false);
  let tcpProxyPort = $state(4403);
  let tcpProxySaving = $state(false);
  let tcpProxySaved = $state(false);
  let tcpProxyError = $state<string | null>(null);

  // Transport (BLE vs TCP) — only one mode is active at a time.
  let transportMode = $state<'ble' | 'tcp'>('ble');
  let tcpHost = $state('');
  let tcpPort = $state(4403);
  let transportSaving = $state(false);
  let transportSaved = $state(false);
  let transportError = $state<string | null>(null);

  // Nicklist cleanup settings (IRC NAMES pruning)
  let nicklistEnabled = $state(true);
  let nicklistTtlDays = $state(14);
  let nicklistSaving = $state(false);
  let nicklistSaved = $state(false);
  let nicklistCleaning = $state(false);
  let nicklistCleaned = $state(false);

  onMount(async () => {
    try {
      const [ircRes, trRes, tcpRes, nlRes, transportRes] = await Promise.all([
        fetch(`${API_BASE}/api/irc/config`),
        fetch(`${API_BASE}/api/traceroutes/config`),
        fetch(`${API_BASE}/api/tcp-proxy/config`),
        fetch(`${API_BASE}/api/nicklist/config`),
        fetch(`${API_BASE}/api/transport/config`),
      ]);
      if (transportRes.ok) {
        const { data } = await transportRes.json();
        transportMode = data.mode === 'tcp' ? 'tcp' : 'ble';
        tcpHost = data.tcp_host;
        tcpPort = data.tcp_port;
      }
      if (ircRes.ok) {
        const { data } = await ircRes.json();
        ircEnabled = data.enabled;
        ircPort = data.port;
      }
      if (trRes.ok) {
        const { data } = await trRes.json();
        tracerouteEnabled = data.enabled;
      }
      if (tcpRes.ok) {
        const { data } = await tcpRes.json();
        tcpProxyEnabled = data.enabled;
        tcpProxyPort = data.port;
      }
      if (nlRes.ok) {
        const { data } = await nlRes.json();
        nicklistEnabled = data.enabled;
        nicklistTtlDays = data.ttl_days;
      }
    } catch {
      // Backend not reachable
    }
  });

  async function saveTracerouteConfig() {
    tracerouteSaving = true;
    tracerouteSaved = false;
    try {
      const res = await fetch(`${API_BASE}/api/traceroutes/config`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ enabled: tracerouteEnabled }),
      });
      if (res.ok) {
        tracerouteSaved = true;
        setTimeout(() => tracerouteSaved = false, 3000);
      }
    } catch { /* */ }
    finally { tracerouteSaving = false; }
  }

  async function saveIrcConfig() {
    ircSaving = true;
    ircSaved = false;
    ircError = null;
    try {
      const res = await fetch(`${API_BASE}/api/irc/config`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ enabled: ircEnabled, port: ircPort }),
      });
      if (res.ok) {
        ircSaved = true;
        setTimeout(() => ircSaved = false, 3000);
      } else {
        const body = await res.json().catch(() => ({}));
        ircError = body.error ?? 'Failed to save';
      }
    } catch (e) {
      ircError = `Error: ${e}`;
    } finally {
      ircSaving = false;
    }
  }

  async function saveTcpProxyConfig() {
    tcpProxySaving = true;
    tcpProxySaved = false;
    tcpProxyError = null;
    try {
      const res = await fetch(`${API_BASE}/api/tcp-proxy/config`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ enabled: tcpProxyEnabled, port: tcpProxyPort }),
      });
      if (res.ok) {
        tcpProxySaved = true;
        setTimeout(() => tcpProxySaved = false, 3000);
      } else {
        const body = await res.json().catch(() => ({}));
        tcpProxyError = body.error ?? 'Failed to save';
      }
    } catch (e) {
      tcpProxyError = `Error: ${e}`;
    } finally {
      tcpProxySaving = false;
    }
  }

  async function saveNicklistConfig() {
    nicklistSaving = true;
    nicklistSaved = false;
    try {
      const res = await fetch(`${API_BASE}/api/nicklist/config`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ enabled: nicklistEnabled, ttl_days: nicklistTtlDays }),
      });
      if (res.ok) {
        nicklistSaved = true;
        setTimeout(() => nicklistSaved = false, 3000);
      }
    } catch { /* */ }
    finally { nicklistSaving = false; }
  }

  async function saveTransportConfig() {
    transportSaving = true;
    transportSaved = false;
    transportError = null;
    try {
      const res = await fetch(`${API_BASE}/api/transport/config`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          mode: transportMode,
          tcp_host: tcpHost,
          tcp_port: tcpPort,
        }),
      });
      if (res.ok) {
        transportSaved = true;
        setTimeout(() => (transportSaved = false), 3000);
      } else {
        transportError = `HTTP ${res.status}`;
      }
    } catch (e) {
      transportError = `${e}`;
    } finally {
      transportSaving = false;
    }
  }

  async function connectTcp() {
    if (!tcpHost.trim()) {
      transportError = 'Host is required';
      return;
    }
    transportError = null;
    try {
      const address = `${tcpHost.trim()}:${tcpPort}`;
      const res = await fetch(`${API_BASE}/api/connect`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ device_address: address }),
      });
      if (!res.ok) {
        const body = await res.json().catch(() => ({}));
        transportError = body.error ?? `HTTP ${res.status}`;
      }
    } catch (e) {
      transportError = `${e}`;
    }
  }

  async function runNicklistCleanup() {
    nicklistCleaning = true;
    nicklistCleaned = false;
    try {
      const res = await fetch(`${API_BASE}/api/nicklist/cleanup`, { method: 'POST' });
      if (res.ok) {
        nicklistCleaned = true;
        setTimeout(() => nicklistCleaned = false, 3000);
      }
    } catch { /* */ }
    finally { nicklistCleaning = false; }
  }

  async function handleScan() {
    selectedDeviceId = null;
    await connection.scan();
  }

  function selectDevice(deviceId: string) {
    selectedDeviceId = deviceId;
  }

  async function handleConnect() {
    if (!selectedDeviceId) return;
    await connection.connect(selectedDeviceId, pin || undefined);
    pin = '';
    selectedDeviceId = null;
  }

  async function handleDisconnect() {
    await connection.disconnect();
  }

  function formatRssi(rssi: number | null): string {
    if (rssi === null) return '--';
    return `${rssi} dBm`;
  }

  const selectedDevice = $derived(
    connection.devices.find(d => d.id === selectedDeviceId)
  );

  // --- Basemap (PMTiles) settings ---

  interface TileStatus {
    present: boolean;
    path: string;
    size_bytes: number | null;
    source_url: string | null;
    bbox: [number, number, number, number] | null;
    max_zoom: number | null;
    downloaded_at: string | null;
    job_active: boolean;
  }

  interface TileProgress {
    phase: string;
    done: number;
    total: number;
    message: string | null;
  }

  let tileStatus = $state<TileStatus | null>(null);
  let tileProgress = $state<TileProgress | null>(null);
  let tileError = $state<string | null>(null);

  // Defaults — operator fills this in. Protomaps daily build URLs look like
  // `https://build.protomaps.com/YYYYMMDD.pmtiles`.
  let tileSourceUrl = $state('');
  let tileMinLon = $state(10.0);
  let tileMinLat = $state(55.0);
  let tileMaxLon = $state(20.0);
  let tileMaxLat = $state(65.0);
  let tileMaxZoom = $state(12);

  function fmtBytes(n: number | null): string {
    if (n == null) return '—';
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KiB`;
    if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MiB`;
    return `${(n / 1024 / 1024 / 1024).toFixed(2)} GiB`;
  }

  async function loadTileStatus() {
    try {
      const res = await fetch(`${API_BASE}/api/map/tiles/status`);
      if (!res.ok) return;
      const { data } = (await res.json()) as { data: TileStatus };
      tileStatus = data;
      if (data.source_url) tileSourceUrl = data.source_url;
      if (data.bbox) {
        tileMinLon = data.bbox[0];
        tileMinLat = data.bbox[1];
        tileMaxLon = data.bbox[2];
        tileMaxLat = data.bbox[3];
      }
      if (data.max_zoom != null) tileMaxZoom = data.max_zoom;
    } catch {
      /* ignore */
    }
  }

  /** Snap the bbox inputs to the bounding box of all known node positions. */
  function useBboxFromNodes() {
    const pts = mapState.positionsList;
    if (pts.length === 0) {
      tileError = 'No known node positions yet.';
      return;
    }
    const lons = pts.map((p) => p.longitude);
    const lats = pts.map((p) => p.latitude);
    const padLon = 0.2;
    const padLat = 0.2;
    tileMinLon = Math.min(...lons) - padLon;
    tileMaxLon = Math.max(...lons) + padLon;
    tileMinLat = Math.min(...lats) - padLat;
    tileMaxLat = Math.max(...lats) + padLat;
    tileError = null;
  }

  async function startTileDownload() {
    tileError = null;
    if (!tileSourceUrl.trim()) {
      tileError = 'Source URL is required.';
      return;
    }
    try {
      const res = await fetch(`${API_BASE}/api/map/tiles/download`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          source_url: tileSourceUrl.trim(),
          bbox: [tileMinLon, tileMinLat, tileMaxLon, tileMaxLat],
          max_zoom: tileMaxZoom,
        }),
      });
      if (!res.ok) {
        const body = await res.json().catch(() => ({}));
        tileError = body.error ?? `HTTP ${res.status}`;
        return;
      }
      await loadTileStatus();
    } catch (e) {
      tileError = `${e}`;
    }
  }

  async function cancelTileDownload() {
    try {
      await fetch(`${API_BASE}/api/map/tiles/cancel`, { method: 'POST' });
    } catch {
      /* ignore */
    }
  }

  let uploadFile = $state<File | null>(null);
  let uploading = $state(false);
  let uploadPct = $state(0);

  function onFilePick(e: Event) {
    const input = e.target as HTMLInputElement;
    uploadFile = input.files?.[0] ?? null;
  }

  async function uploadBasemap() {
    if (!uploadFile) return;
    tileError = null;
    uploading = true;
    uploadPct = 0;
    try {
      // Use XHR for upload-progress reporting; fetch() doesn't expose it.
      await new Promise<void>((resolve, reject) => {
        const xhr = new XMLHttpRequest();
        xhr.open('POST', `${API_BASE}/api/map/tiles/upload`);
        xhr.setRequestHeader('Content-Type', 'application/octet-stream');
        xhr.upload.onprogress = (ev) => {
          if (ev.lengthComputable) uploadPct = Math.round((ev.loaded / ev.total) * 100);
        };
        xhr.onload = () =>
          xhr.status >= 200 && xhr.status < 300
            ? resolve()
            : reject(new Error(`HTTP ${xhr.status}: ${xhr.responseText}`));
        xhr.onerror = () => reject(new Error('upload failed'));
        xhr.send(uploadFile);
      });
      uploadFile = null;
      await loadTileStatus();
    } catch (e) {
      tileError = `${e}`;
    } finally {
      uploading = false;
    }
  }

  const progressPct = $derived(
    tileProgress && tileProgress.total > 0
      ? Math.round((tileProgress.done / tileProgress.total) * 100)
      : 0,
  );

  /** pmtiles CLI one-liner that mirrors the form's current bbox + zoom — so the
   *  operator can run the same extraction on a 64-bit host, then upload the
   *  resulting file. */
  const extractCommand = $derived(() => {
    const url = tileSourceUrl.trim() || 'https://build.protomaps.com/YYYYMMDD.pmtiles';
    const bbox = `${tileMinLon},${tileMinLat},${tileMaxLon},${tileMaxLat}`;
    return `pmtiles extract '${url}' basemap.pmtiles --bbox=${bbox} --maxzoom=${tileMaxZoom}`;
  });

  let cmdCopied = $state(false);
  async function copyExtractCommand() {
    try {
      await navigator.clipboard.writeText(extractCommand());
      cmdCopied = true;
      setTimeout(() => (cmdCopied = false), 2000);
    } catch {
      /* clipboard denied */
    }
  }

  // Live progress via WS
  const unsubscribeTileProgress = ws.on('tile_download_progress', (data) => {
    tileProgress = data as TileProgress;
    if (tileProgress.phase === 'done' || tileProgress.phase === 'cancelled') {
      loadTileStatus();
    } else if (tileProgress.phase === 'error') {
      tileError = tileProgress.message ?? 'Tile download failed.';
      loadTileStatus();
    }
  });

  onMount(() => {
    loadTileStatus();
  });
  onDestroy(() => {
    unsubscribeTileProgress();
  });
</script>

<div class="page">
  <h1 class="text-headline-lg">SYSTEM_CONFIG</h1>

  <!-- Transport selection — BLE or TCP, never both. -->
  <section class="card">
    <div class="card-header">
      <h2 class="text-label-lg">TRANSPORT</h2>
      <div class="status-row">
        <span class="text-body-sm status-label">{transportMode.toUpperCase()}</span>
      </div>
    </div>
    <p class="text-body-sm hint">
      Choose how the backend reaches its Meshtastic node. Only one transport is
      active at a time; changes take effect after a backend restart.
    </p>
    <div class="irc-form">
      <div class="transport-tabs">
        <button
          class="tab"
          class:active={transportMode === 'ble'}
          onclick={() => (transportMode = 'ble')}
        >
          BLUETOOTH
        </button>
        <button
          class="tab"
          class:active={transportMode === 'tcp'}
          onclick={() => (transportMode = 'tcp')}
        >
          TCP
        </button>
      </div>
      {#if transportMode === 'tcp'}
        <div class="field-row">
          <label class="text-label-sm" for="tcp-host">HOST</label>
          <input
            id="tcp-host"
            type="text"
            class="text-input text-mono"
            placeholder="192.168.1.42"
            bind:value={tcpHost}
          />
        </div>
        <div class="field-row">
          <label class="text-label-sm" for="tcp-port-conn">PORT</label>
          <input
            id="tcp-port-conn"
            type="number"
            min="1"
            max="65535"
            class="port-input text-mono"
            bind:value={tcpPort}
          />
        </div>
      {/if}
      <div class="irc-actions">
        <Button variant="primary" onclick={saveTransportConfig} disabled={transportSaving}>
          {transportSaving ? 'SAVING...' : 'SAVE'}
        </Button>
        {#if transportMode === 'tcp'}
          <Button variant="secondary" onclick={connectTcp}>CONNECT</Button>
        {/if}
        {#if transportSaved}
          <span class="save-ok text-label-sm">SAVED — RESTART BACKEND TO APPLY</span>
        {/if}
      </div>
      {#if transportError}
        <div class="irc-error text-body-sm">{transportError}</div>
      {/if}
    </div>
  </section>

  {#if connection.isConnected}
    <!-- Connected state -->
    <section class="card">
      <div class="card-header">
        <h2 class="text-label-lg">ACTIVE CONNECTION</h2>
        <div class="status-row">
          <span class="status-dot connected"></span>
          <span class="text-body-sm status-label">CONNECTED</span>
        </div>
      </div>

      <div class="connected-info">
        <div class="info-row">
          <span class="text-label-sm">DEVICE</span>
          <span class="text-mono value">{connection.status.device_name ?? 'Unknown'}</span>
        </div>
        {#if connection.status.device_id}
          <div class="info-row">
            <span class="text-label-sm">ID</span>
            <span class="text-mono value id-text">{connection.status.device_id}</span>
          </div>
        {/if}
        {#if connection.status.connected_since}
          <div class="info-row">
            <span class="text-label-sm">UPTIME</span>
            <span class="text-mono value">{new Date(connection.status.connected_since).toLocaleString()}</span>
          </div>
        {/if}
        <div class="actions">
          <Button variant="secondary" onclick={handleDisconnect}>DISCONNECT</Button>
        </div>
        <p class="hint text-body-sm">Disconnecting clears the saved device. You will need to re-pair on next startup.</p>
      </div>
    </section>

  {:else if connection.status.state === 'reconnecting'}
    <!-- Reconnecting state -->
    <section class="card">
      <div class="card-header">
        <h2 class="text-label-lg">RECONNECTING</h2>
        <div class="status-row">
          <span class="status-dot reconnecting"></span>
          <span class="text-body-sm status-label">ATTEMPT {connection.status.reconnect_attempts}</span>
        </div>
      </div>
      <p class="text-body-sm hint">The backend is reconnecting to the previously paired device. This happens automatically.</p>
      <div class="actions">
        <Button variant="secondary" onclick={handleDisconnect}>CANCEL &amp; FORGET DEVICE</Button>
      </div>
    </section>

  {:else if selectedDeviceId}
    <!-- Device selected — confirm + optional PIN -->
    <section class="card">
      <div class="card-header">
        <h2 class="text-label-lg">PAIR DEVICE</h2>
      </div>

      <div class="pair-form">
        <div class="info-row">
          <span class="text-label-sm">DEVICE</span>
          <span class="text-mono value">{selectedDevice?.name ?? 'Unknown'}</span>
        </div>
        <div class="info-row">
          <span class="text-label-sm">ID</span>
          <span class="text-mono value id-text">{selectedDeviceId}</span>
        </div>
        {#if selectedDevice?.rssi != null}
          <div class="info-row">
            <span class="text-label-sm">SIGNAL</span>
            <span class="text-mono value">{formatRssi(selectedDevice.rssi)}</span>
          </div>
        {/if}

        <div class="pin-section">
          <label class="text-label-sm" for="pin-input">PIN CODE (IF REQUIRED)</label>
          <input
            id="pin-input"
            type="text"
            class="pin-input text-mono"
            placeholder="000000"
            maxlength="6"
            inputmode="numeric"
            bind:value={pin}
          />
        </div>

        <div class="pair-actions">
          <Button variant="secondary" onclick={() => selectedDeviceId = null}>BACK</Button>
          <Button variant="primary" onclick={handleConnect}>CONNECT</Button>
        </div>
      </div>
    </section>

  {:else if transportMode === 'ble'}
    <!-- No device — scan and select (BLE only) -->
    <section class="card">
      <div class="card-header">
        <h2 class="text-label-lg">BLUETOOTH DEVICE</h2>
        <div class="status-row">
          <span class="status-dot"></span>
          <span class="text-body-sm status-label">NOT CONNECTED</span>
        </div>
      </div>

      <p class="text-body-sm hint">Scan for nearby Meshtastic devices and select one to pair with. The backend will remember the device and auto-connect on restart.</p>

      <div class="actions">
        <Button variant="primary" onclick={handleScan} disabled={connection.scanning}>
          {connection.scanning ? 'SCANNING...' : 'SCAN FOR DEVICES'}
        </Button>
      </div>

      {#if connection.scanning}
        <p class="scan-status text-mono">// SCANNING FOR MESHTASTIC DEVICES (10S)...</p>
      {/if}

      {#if connection.devices.length > 0}
        <div class="device-list">
          <div class="device-list-header">
            <span class="text-label-sm">DEVICE</span>
            <span class="text-label-sm">SIGNAL</span>
            <span></span>
          </div>
          {#each connection.devices as device}
            <button class="device-row" onclick={() => selectDevice(device.id)}>
              <div class="device-info">
                <span class="device-name text-body-md">{device.name ?? 'Unknown Device'}</span>
                <span class="device-id text-mono">{device.id}</span>
              </div>
              <span class="text-mono rssi">{formatRssi(device.rssi)}</span>
              <span class="select-arrow text-label-sm">SELECT &gt;</span>
            </button>
          {/each}
        </div>
      {:else if !connection.scanning}
        <p class="no-devices text-mono">// NO DEVICES FOUND</p>
      {/if}
    </section>

    <section class="card">
      <div class="card-header">
        <h2 class="text-label-lg">NOTES</h2>
      </div>
      <ul class="notes">
        <li class="text-body-sm">Disconnect the Meshtastic phone app first — only one BLE client at a time.</li>
        <li class="text-body-sm">On macOS, grant Bluetooth permission to your terminal in System Settings.</li>
        <li class="text-body-sm">Once paired, the backend reconnects automatically on restart.</li>
      </ul>
    </section>
  {/if}

  <!-- Auto-Traceroute Settings -->
  <section class="card">
    <div class="card-header">
      <h2 class="text-label-lg">AUTO TRACEROUTE</h2>
      <div class="status-row">
        <span class="status-dot" class:connected={tracerouteEnabled}></span>
        <span class="text-body-sm status-label">{tracerouteEnabled ? 'ENABLED' : 'DISABLED'}</span>
      </div>
    </div>

    <p class="text-body-sm hint">
      Periodically sends traceroute requests to all active nodes to map mesh topology and link quality.
      Runs every 30 minutes with 10 second spacing between nodes to avoid flooding.
    </p>

    <div class="irc-form">
      <div class="toggle-row">
        <label class="text-label-sm" for="tr-enabled">ENABLED</label>
        <button
          id="tr-enabled"
          class="toggle-switch"
          class:on={tracerouteEnabled}
          onclick={() => tracerouteEnabled = !tracerouteEnabled}
          aria-label="Toggle auto traceroute"
        >
          <span class="toggle-knob"></span>
        </button>
      </div>

      <div class="irc-actions">
        <Button variant="primary" onclick={saveTracerouteConfig} disabled={tracerouteSaving}>
          {tracerouteSaving ? 'SAVING...' : 'SAVE'}
        </Button>
        {#if tracerouteSaved}
          <span class="save-ok text-label-sm">SAVED</span>
        {/if}
      </div>
    </div>
  </section>

  <!-- IRC Gateway Settings -->
  <section class="card">
    <div class="card-header">
      <h2 class="text-label-lg">IRC GATEWAY</h2>
      <div class="status-row">
        <span class="status-dot" class:connected={ircEnabled}></span>
        <span class="text-body-sm status-label">{ircEnabled ? 'ENABLED' : 'DISABLED'}</span>
      </div>
    </div>

    <p class="text-body-sm hint">
      The IRC gateway lets you connect with any IRC client (irssi, weechat, HexChat) to chat on the mesh.
      Meshtastic channels map to IRC channels, nodes appear as users.
    </p>

    <div class="irc-form">
      <div class="toggle-row">
        <label class="text-label-sm" for="irc-enabled">ENABLED</label>
        <button
          id="irc-enabled"
          class="toggle-switch"
          class:on={ircEnabled}
          onclick={() => ircEnabled = !ircEnabled}
          aria-label="Toggle IRC gateway"
        >
          <span class="toggle-knob"></span>
        </button>
      </div>

      <div class="field-row">
        <label class="text-label-sm" for="irc-port">PORT</label>
        <input
          id="irc-port"
          type="number"
          class="port-input text-mono"
          min="1024"
          max="65535"
          bind:value={ircPort}
          disabled={!ircEnabled}
        />
      </div>

      <div class="irc-actions">
        <Button variant="primary" onclick={saveIrcConfig} disabled={ircSaving}>
          {ircSaving ? 'SAVING...' : 'SAVE'}
        </Button>
        {#if ircSaved}
          <span class="save-ok text-label-sm">SAVED — RESTART BACKEND TO APPLY</span>
        {/if}
      </div>

      {#if ircError}
        <div class="irc-error text-body-sm">{ircError}</div>
      {/if}
    </div>

    {#if ircEnabled}
      <div class="irc-connect-info">
        <span class="text-label-sm">CONNECT WITH</span>
        <code class="text-mono connect-cmd">/connect localhost {ircPort}</code>
      </div>
    {/if}

    <!-- Nicklist cleanup lives under IRC GATEWAY since it only affects IRC. -->
    <div class="subsection">
      <div class="subsection-header">
        <span class="text-label-sm">NICKLIST CLEANUP</span>
        <span class="status-label text-body-sm">
          {nicklistEnabled ? 'ENABLED' : 'DISABLED'}
        </span>
      </div>

      <p class="text-body-sm hint">
        With cleanup enabled, a node only appears in an IRC channel's nicklist
        if it has sent a text message on that channel within the last N days.
        Runs every 30 minutes; you can also force it now or use
        <code class="text-mono">/clean</code> from any IRC client.
      </p>

      <div class="irc-form">
        <div class="toggle-row">
          <label class="text-label-sm" for="nl-enabled">ENABLED</label>
          <button
            id="nl-enabled"
            class="toggle-switch"
            class:on={nicklistEnabled}
            onclick={() => nicklistEnabled = !nicklistEnabled}
            aria-label="Toggle nicklist cleanup"
          >
            <span class="toggle-knob"></span>
          </button>
        </div>

        <div class="field-row">
          <label class="text-label-sm" for="nl-ttl">TTL (DAYS)</label>
          <input
            id="nl-ttl"
            type="number"
            class="port-input text-mono"
            min="1"
            max="365"
            bind:value={nicklistTtlDays}
            disabled={!nicklistEnabled}
          />
        </div>

        <div class="irc-actions">
          <Button variant="primary" onclick={saveNicklistConfig} disabled={nicklistSaving}>
            {nicklistSaving ? 'SAVING...' : 'SAVE'}
          </Button>
          <Button variant="secondary" onclick={runNicklistCleanup} disabled={nicklistCleaning}>
            {nicklistCleaning ? 'CLEANING...' : 'CLEAN NOW'}
          </Button>
          {#if nicklistSaved}
            <span class="save-ok text-label-sm">SAVED</span>
          {/if}
          {#if nicklistCleaned}
            <span class="save-ok text-label-sm">CLEANUP SENT</span>
          {/if}
        </div>
      </div>
    </div>
  </section>

  <!-- TCP Proxy (Meshtastic stream) -->
  <section class="card">
    <div class="card-header">
      <h2 class="text-label-lg">TCP PROXY</h2>
      <div class="status-row">
        <span class="status-dot" class:connected={tcpProxyEnabled}></span>
        <span class="text-body-sm status-label">{tcpProxyEnabled ? 'ENABLED' : 'DISABLED'}</span>
      </div>
    </div>

    <p class="text-body-sm hint">
      Exposes the Meshtastic stream protocol over TCP so the official Meshtastic app
      (or any stream-protocol client) can connect while the backend keeps ingesting
      data. ToRadio / FromRadio bytes are forwarded verbatim — clients can view live
      data and change device settings.
    </p>

    <p class="text-body-sm hint warn">
      // WARNING: grants full device control to anyone on your network. Firewall the port.
    </p>

    <div class="irc-form">
      <div class="toggle-row">
        <label class="text-label-sm" for="tcp-enabled">ENABLED</label>
        <button
          id="tcp-enabled"
          class="toggle-switch"
          class:on={tcpProxyEnabled}
          onclick={() => tcpProxyEnabled = !tcpProxyEnabled}
          aria-label="Toggle TCP proxy"
        >
          <span class="toggle-knob"></span>
        </button>
      </div>

      <div class="field-row">
        <label class="text-label-sm" for="tcp-port">PORT</label>
        <input
          id="tcp-port"
          type="number"
          class="port-input text-mono"
          min="1024"
          max="65535"
          bind:value={tcpProxyPort}
          disabled={!tcpProxyEnabled}
        />
      </div>

      <div class="irc-actions">
        <Button variant="primary" onclick={saveTcpProxyConfig} disabled={tcpProxySaving}>
          {tcpProxySaving ? 'SAVING...' : 'SAVE'}
        </Button>
        {#if tcpProxySaved}
          <span class="save-ok text-label-sm">SAVED — RESTART BACKEND TO APPLY</span>
        {/if}
      </div>

      {#if tcpProxyError}
        <div class="irc-error text-body-sm">{tcpProxyError}</div>
      {/if}
    </div>

    {#if tcpProxyEnabled}
      <div class="irc-connect-info">
        <span class="text-label-sm">CONNECT FROM APP</span>
        <code class="text-mono connect-cmd">&lt;host&gt;:{tcpProxyPort}</code>
      </div>
    {/if}
  </section>

  <!-- Offline Basemap (PMTiles) -->
  <section class="card">
    <div class="card-header">
      <h2 class="text-label-lg">OFFLINE BASEMAP</h2>
      <div class="status-row">
        <span class="status-dot" class:connected={tileStatus?.present}></span>
        <span class="text-body-sm status-label">
          {tileStatus?.present ? 'INSTALLED' : 'NOT INSTALLED'}
        </span>
      </div>
    </div>

    <p class="text-body-sm hint">
      Downloads a vector basemap for the chosen bounding box from a source PMTiles
      URL (e.g. Protomaps daily build). The subset is saved locally so the map
      works without internet.
    </p>

    {#if tileStatus}
      <div class="info-row">
        <span class="text-label-sm">FILE</span>
        <span class="text-mono value id-text">{tileStatus.path}</span>
      </div>
      <div class="info-row">
        <span class="text-label-sm">SIZE</span>
        <span class="text-mono value">{fmtBytes(tileStatus.size_bytes)}</span>
      </div>
      {#if tileStatus.bbox}
        <div class="info-row">
          <span class="text-label-sm">BBOX</span>
          <span class="text-mono value">
            {tileStatus.bbox.map((v) => v.toFixed(3)).join(', ')}
          </span>
        </div>
      {/if}
      {#if tileStatus.downloaded_at}
        <div class="info-row">
          <span class="text-label-sm">UPDATED</span>
          <span class="text-mono value">{new Date(tileStatus.downloaded_at).toLocaleString()}</span>
        </div>
      {/if}
    {/if}

    <div class="irc-form">
      <div class="field-row wide">
        <label class="text-label-sm" for="tile-url">SOURCE URL</label>
        <input
          id="tile-url"
          type="url"
          class="text-input text-mono"
          placeholder="https://build.protomaps.com/YYYYMMDD.pmtiles"
          bind:value={tileSourceUrl}
          disabled={tileStatus?.job_active}
        />
      </div>

      <div class="bbox-grid">
        <label class="text-label-sm" for="bbox-min-lat">MIN LAT</label>
        <input id="bbox-min-lat" type="number" step="0.001" class="text-mono bbox-input" bind:value={tileMinLat} disabled={tileStatus?.job_active} />
        <label class="text-label-sm" for="bbox-min-lon">MIN LON</label>
        <input id="bbox-min-lon" type="number" step="0.001" class="text-mono bbox-input" bind:value={tileMinLon} disabled={tileStatus?.job_active} />
        <label class="text-label-sm" for="bbox-max-lat">MAX LAT</label>
        <input id="bbox-max-lat" type="number" step="0.001" class="text-mono bbox-input" bind:value={tileMaxLat} disabled={tileStatus?.job_active} />
        <label class="text-label-sm" for="bbox-max-lon">MAX LON</label>
        <input id="bbox-max-lon" type="number" step="0.001" class="text-mono bbox-input" bind:value={tileMaxLon} disabled={tileStatus?.job_active} />
      </div>

      <div class="field-row">
        <label class="text-label-sm" for="tile-zoom">MAX ZOOM</label>
        <input
          id="tile-zoom"
          type="number"
          min="0"
          max="16"
          class="port-input text-mono"
          bind:value={tileMaxZoom}
          disabled={tileStatus?.job_active}
        />
      </div>

      <div class="irc-actions">
        {#if tileStatus?.job_active}
          <Button variant="secondary" onclick={cancelTileDownload}>CANCEL</Button>
        {:else}
          <Button variant="primary" onclick={startTileDownload}>DOWNLOAD</Button>
          <Button variant="secondary" onclick={useBboxFromNodes}>USE NODE BBOX</Button>
        {/if}
      </div>

      {#if tileProgress && tileStatus?.job_active}
        <div class="progress">
          <div class="progress-bar">
            <div class="progress-fill" style="width: {progressPct}%"></div>
          </div>
          <span class="text-mono progress-label">
            {tileProgress.phase.toUpperCase()} · {tileProgress.done} / {tileProgress.total} ({progressPct}%)
          </span>
        </div>
      {/if}

      {#if tileError}
        <div class="irc-error text-body-sm">{tileError}</div>
      {/if}
    </div>

    <div class="subsection">
      <div class="subsection-header">
        <span class="text-label-sm">OR UPLOAD A PRE-BUILT FILE</span>
      </div>
      <p class="text-body-sm hint">
        Useful when the host can't address huge source archives (32-bit ARM).
        Build <code class="text-mono">basemap.pmtiles</code> on your laptop, then
        upload it here — the backend just writes the bytes to disk.
      </p>

      <p class="text-body-sm hint">
        Install the pmtiles CLI (<code class="text-mono">brew install protomaps/tap/pmtiles</code>
        or <a href="https://github.com/protomaps/go-pmtiles/releases">binaries</a>),
        run this on your laptop with the bbox/zoom above, then upload:
      </p>
      <div class="cmd-box">
        <code class="text-mono cmd-text">{extractCommand()}</code>
        <Button variant="secondary" onclick={copyExtractCommand}>
          {cmdCopied ? 'COPIED' : 'COPY'}
        </Button>
      </div>
      <div class="irc-form">
        <input
          type="file"
          accept=".pmtiles,application/octet-stream"
          onchange={onFilePick}
          disabled={uploading}
        />
        <div class="irc-actions">
          <Button variant="primary" onclick={uploadBasemap} disabled={!uploadFile || uploading}>
            {uploading ? `UPLOADING ${uploadPct}%` : 'UPLOAD'}
          </Button>
          {#if uploadFile}
            <span class="text-mono hint">
              {uploadFile.name} · {fmtBytes(uploadFile.size)}
            </span>
          {/if}
        </div>
        {#if uploading}
          <div class="progress">
            <div class="progress-bar"><div class="progress-fill" style="width: {uploadPct}%"></div></div>
          </div>
        {/if}
      </div>
    </div>
  </section>

  {#if connection.error}
    <div class="error-bar">
      <span class="text-body-sm">{connection.error}</span>
    </div>
  {/if}
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    max-width: 700px;
  }

  h1 { color: var(--on-surface); }

  .card {
    background: var(--surface-container-highest);
    padding: var(--space-6);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .status-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .status-dot {
    width: 8px;
    height: 8px;
    background: var(--error);
  }

  .status-dot.connected { background: var(--primary-container); }
  .status-dot.reconnecting {
    background: var(--tertiary-container);
    animation: pulse 1.5s ease-in-out infinite;
  }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.3; }
  }

  .status-label {
    color: var(--on-surface-variant);
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }

  .connected-info, .pair-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .info-row {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  .info-row .text-label-sm {
    width: 120px;
    flex-shrink: 0;
    color: var(--on-surface-variant);
  }

  .value {
    color: var(--primary-container);
    font-size: 13px;
  }

  .id-text { font-size: 11px; opacity: 0.6; }

  .hint { color: var(--on-surface-variant); }
  .hint.warn { color: var(--tertiary-container, var(--error)); }

  .actions { margin-top: var(--space-2); }

  .pair-actions {
    display: flex;
    gap: var(--space-3);
    margin-top: var(--space-2);
  }

  .pin-section {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }

  .pin-input {
    background: var(--surface-container-lowest);
    border: 1px solid color-mix(in srgb, var(--outline-variant) 20%, transparent);
    color: var(--on-surface);
    font-family: var(--font-mono);
    font-size: 18px;
    letter-spacing: 8px;
    padding: var(--space-3) var(--space-4);
    width: 180px;
    text-align: center;
    outline: none;
    transition: border-color 0.15s;
  }

  .pin-input:focus {
    border-color: var(--primary-container);
  }

  .pin-input::placeholder {
    color: var(--on-surface-variant);
    opacity: 0.3;
    letter-spacing: 8px;
  }

  .scan-status {
    color: var(--primary-container);
    opacity: 0.7;
    font-size: 12px;
  }

  .device-list { display: flex; flex-direction: column; }

  .device-list-header {
    display: grid;
    grid-template-columns: 1fr 100px 100px;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    background: var(--surface-container-high);
  }

  .device-row {
    display: grid;
    grid-template-columns: 1fr 100px 100px;
    gap: var(--space-3);
    align-items: center;
    padding: var(--space-3);
    background: var(--surface-container);
    border: none;
    cursor: pointer;
    text-align: left;
    transition: background 0.15s;
  }

  .device-row:hover { background: var(--surface-container-high); }

  .device-info { display: flex; flex-direction: column; gap: 2px; }
  .device-name { color: var(--on-surface); }
  .device-id { font-size: 11px; color: var(--on-surface-variant); opacity: 0.5; }
  .rssi { color: var(--secondary); font-size: 13px; }
  .select-arrow { color: var(--primary-fixed-dim); text-align: right; }

  .no-devices {
    color: var(--primary-container);
    opacity: 0.4;
    font-size: 12px;
  }

  .error-bar {
    background: var(--error-container);
    color: var(--on-error);
    padding: var(--space-3) var(--space-4);
  }

  .notes {
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .notes li {
    color: var(--on-surface-variant);
    padding-left: var(--space-4);
    position: relative;
  }

  .notes li::before {
    content: '>';
    position: absolute;
    left: 0;
    color: var(--outline);
    font-family: var(--font-mono);
  }

  /* IRC section */
  .irc-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .toggle-row {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  .toggle-row .text-label-sm {
    width: 120px;
    color: var(--on-surface-variant);
  }

  .toggle-switch {
    width: 44px;
    height: 24px;
    background: var(--surface-container-lowest);
    border: none;
    padding: 2px;
    cursor: pointer;
    position: relative;
    transition: background 0.2s;
  }

  .toggle-switch.on {
    background: var(--primary-container);
  }

  .toggle-knob {
    display: block;
    width: 20px;
    height: 20px;
    background: var(--on-surface-variant);
    transition: transform 0.2s, background 0.2s;
  }

  .toggle-switch.on .toggle-knob {
    transform: translateX(20px);
    background: var(--on-primary-container);
  }

  .field-row {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  .field-row .text-label-sm {
    width: 120px;
    color: var(--on-surface-variant);
  }

  .port-input {
    background: var(--surface-container-lowest);
    border: 1px solid color-mix(in srgb, var(--outline-variant) 20%, transparent);
    color: var(--on-surface);
    font-family: var(--font-mono);
    font-size: 14px;
    padding: var(--space-2) var(--space-3);
    width: 120px;
    outline: none;
    transition: border-color 0.15s;
  }

  .port-input:focus {
    border-color: var(--primary-container);
  }

  .port-input:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .irc-actions {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin-top: var(--space-1);
  }

  .save-ok {
    color: var(--primary-container);
  }

  .irc-error {
    color: var(--error);
  }

  .irc-connect-info {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin-top: var(--space-2);
    padding: var(--space-3);
    background: var(--surface-container);
  }

  .subsection {
    margin-top: var(--space-4);
    padding: var(--space-4);
    background: var(--surface-container);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .subsection-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .irc-connect-info .text-label-sm {
    color: var(--on-surface-variant);
  }

  .connect-cmd {
    color: var(--primary-container);
    font-size: 13px;
  }

  .field-row.wide { flex-direction: column; align-items: stretch; gap: var(--space-2); }

  .text-input {
    background: var(--surface-container-lowest);
    border: 1px solid color-mix(in srgb, var(--outline-variant) 20%, transparent);
    color: var(--on-surface);
    font-family: var(--font-mono);
    font-size: 13px;
    padding: var(--space-2) var(--space-3);
    outline: none;
  }
  .text-input:focus { border-color: var(--primary-container); }
  .text-input:disabled { opacity: 0.4; cursor: not-allowed; }

  .bbox-grid {
    display: grid;
    grid-template-columns: 80px 1fr 80px 1fr;
    gap: var(--space-2) var(--space-3);
    align-items: center;
  }
  .bbox-grid .text-label-sm { color: var(--on-surface-variant); }
  .bbox-input {
    background: var(--surface-container-lowest);
    border: 1px solid color-mix(in srgb, var(--outline-variant) 20%, transparent);
    color: var(--on-surface);
    font-family: var(--font-mono);
    font-size: 13px;
    padding: var(--space-2) var(--space-3);
    outline: none;
    width: 100%;
  }
  .bbox-input:focus { border-color: var(--primary-container); }
  .bbox-input:disabled { opacity: 0.4; cursor: not-allowed; }

  .progress {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }
  .progress-bar {
    height: 6px;
    background: var(--surface-container-lowest);
    overflow: hidden;
  }
  .progress-fill {
    height: 100%;
    background: var(--primary-container);
    transition: width 0.2s;
  }
  .progress-label {
    color: var(--on-surface-variant);
    font-size: 11px;
    letter-spacing: 1px;
  }

  .transport-tabs {
    display: flex;
    gap: 0;
    margin-bottom: var(--space-3);
  }
  .transport-tabs .tab {
    flex: 1;
    padding: var(--space-3);
    background: var(--surface-container-lowest);
    border: none;
    color: var(--on-surface-variant);
    font-family: var(--font-headline);
    font-size: 11px;
    letter-spacing: 1px;
    cursor: pointer;
    transition: background 0.15s, color 0.15s;
  }
  .transport-tabs .tab:hover {
    color: var(--on-surface);
  }
  .transport-tabs .tab.active {
    background: var(--surface-container-high);
    color: var(--primary-fixed-dim);
  }

  .cmd-box {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3);
    background: var(--surface-container-lowest);
    overflow: hidden;
  }
  .cmd-text {
    flex: 1;
    font-size: 12px;
    color: var(--primary-container);
    white-space: nowrap;
    overflow-x: auto;
  }
</style>
