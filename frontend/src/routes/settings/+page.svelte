<script lang="ts">
  import { getConnection, getMap, getWs } from '$lib/stores/context';
  import Button from '$lib/components/shared/Button.svelte';
  import Panel from '$lib/components/hud/Panel.svelte';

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
  let ircRequireAuth = $state(false);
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

  // API tokens
  interface ApiToken {
    id: number;
    label: string;
    token_prefix: string;
    scopes: string[];
    channels: number[] | null;
    created_at: string;
    last_used_at: string | null;
    revoked_at: string | null;
  }

  let tokens = $state<ApiToken[]>([]);
  let tokensError = $state<string | null>(null);
  let newTokenLabel = $state('');
  let newTokenScopes = $state<Record<'read' | 'send' | 'admin', boolean>>({
    read: true,
    send: true,
    admin: false,
  });
  let newTokenChannelsStr = $state('');
  let newTokenCreating = $state(false);
  let createdPlaintext = $state<string | null>(null);
  let createdCopied = $state(false);

  async function loadTokens() {
    tokensError = null;
    try {
      const res = await fetch(`${API_BASE}/api/tokens`);
      if (res.ok) {
        const { data } = await res.json();
        tokens = data;
      }
    } catch (e) {
      tokensError = `${e}`;
    }
  }

  async function createToken() {
    tokensError = null;
    const label = newTokenLabel.trim();
    if (!label) {
      tokensError = 'Label is required';
      return;
    }
    const scopes = (['read', 'send', 'admin'] as const).filter((s) => newTokenScopes[s]);
    if (scopes.length === 0) {
      tokensError = 'At least one scope is required';
      return;
    }
    let channels: number[] | null = null;
    const chRaw = newTokenChannelsStr.trim();
    if (chRaw.length > 0) {
      const parsed = chRaw
        .split(',')
        .map((s) => parseInt(s.trim(), 10))
        .filter((n) => Number.isFinite(n) && n >= 0);
      channels = parsed;
    }

    newTokenCreating = true;
    try {
      const res = await fetch(`${API_BASE}/api/tokens`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ label, scopes, channels }),
      });
      if (!res.ok) {
        const body = await res.json().catch(() => ({}));
        tokensError = body.error ?? `HTTP ${res.status}`;
        return;
      }
      const { data } = await res.json();
      createdPlaintext = data.plaintext;
      newTokenLabel = '';
      newTokenChannelsStr = '';
      await loadTokens();
    } catch (e) {
      tokensError = `${e}`;
    } finally {
      newTokenCreating = false;
    }
  }

  async function revokeToken(id: number) {
    if (!confirm('Revoke this token? Any bot using it will stop working.')) return;
    tokensError = null;
    try {
      const res = await fetch(`${API_BASE}/api/tokens/${id}`, { method: 'DELETE' });
      if (!res.ok) {
        const body = await res.json().catch(() => ({}));
        tokensError = body.error ?? `HTTP ${res.status}`;
        return;
      }
      await loadTokens();
    } catch (e) {
      tokensError = `${e}`;
    }
  }

  async function copyCreatedToken() {
    if (!createdPlaintext) return;
    try {
      await navigator.clipboard.writeText(createdPlaintext);
      createdCopied = true;
      setTimeout(() => (createdCopied = false), 2000);
    } catch {
      /* clipboard denied */
    }
  }

  function dismissCreatedToken() {
    createdPlaintext = null;
    createdCopied = false;
  }

  function formatChannels(ch: number[] | null): string {
    if (ch === null) return 'all';
    if (ch.length === 0) return 'none';
    return ch.map((n) => `#${n}`).join(', ');
  }

  function formatTimestamp(ts: string | null): string {
    if (!ts) return '—';
    return new Date(ts).toLocaleString();
  }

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
        ircRequireAuth = data.require_auth ?? false;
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
    await loadTokens();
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
        setTimeout(() => (tracerouteSaved = false), 3000);
      }
    } catch {
      /* */
    } finally {
      tracerouteSaving = false;
    }
  }

  async function saveIrcConfig() {
    ircSaving = true;
    ircSaved = false;
    ircError = null;
    try {
      const res = await fetch(`${API_BASE}/api/irc/config`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          enabled: ircEnabled,
          port: ircPort,
          require_auth: ircRequireAuth,
        }),
      });
      if (res.ok) {
        ircSaved = true;
        setTimeout(() => (ircSaved = false), 3000);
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
        setTimeout(() => (tcpProxySaved = false), 3000);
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
        setTimeout(() => (nicklistSaved = false), 3000);
      }
    } catch {
      /* */
    } finally {
      nicklistSaving = false;
    }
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
        setTimeout(() => (nicklistCleaned = false), 3000);
      }
    } catch {
      /* */
    } finally {
      nicklistCleaning = false;
    }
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

  let forgettingBond = $state(false);
  let bondForgotten = $state(false);
  let cancelling = $state(false);

  async function handleForgetBond() {
    if (
      !confirm(
        'Remove the Bluetooth pairing for this device? Use this after a Meshtastic factory reset — the backend will forget its cached pairing keys so the next connect re-pairs fresh. Linux only.',
      )
    )
      return;
    forgettingBond = true;
    bondForgotten = false;
    const ok = await connection.forgetBond();
    forgettingBond = false;
    if (ok) {
      bondForgotten = true;
      setTimeout(() => (bondForgotten = false), 4000);
    }
  }

  /** One-shot "get me out of this loop" action. Offers to also wipe the
   * BlueZ bond, which is the fix when the node has been factory-reset. */
  async function handleCancelAndForget() {
    const wipeBond = confirm(
      'Stop reconnecting and forget this device?\n\n' +
        'OK  — also wipe the Bluetooth pairing keys (required after a Meshtastic factory reset — Linux only).\n' +
        'Cancel — skip bond removal, only stop reconnecting and forget the saved device.',
    );
    cancelling = true;
    bondForgotten = false;
    try {
      if (wipeBond) {
        const ok = await connection.forgetBond();
        if (ok) bondForgotten = true;
      }
      await connection.disconnect();
      if (wipeBond && bondForgotten) {
        setTimeout(() => (bondForgotten = false), 4000);
      }
    } finally {
      cancelling = false;
    }
  }

  function formatRssi(rssi: number | null): string {
    if (rssi === null) return '--';
    return `${rssi} dBm`;
  }

  const selectedDevice = $derived(
    connection.devices.find((d) => d.id === selectedDeviceId),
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
  <div class="stack">
    <!-- Transport selection -->
    <Panel title="TRANSPORT" idx="01" sub={transportMode.toUpperCase()}>
      <p class="hint">
        Choose how the backend reaches its Meshtastic node. Only one transport is
        active at a time; changes take effect after a backend restart.
      </p>
      <div class="form">
        <div class="tabs">
          <button class="tab" class:on={transportMode === 'ble'} onclick={() => (transportMode = 'ble')}>BLUETOOTH</button>
          <button class="tab" class:on={transportMode === 'tcp'} onclick={() => (transportMode = 'tcp')}>TCP</button>
        </div>
        {#if transportMode === 'tcp'}
          <div class="field-row">
            <label for="tcp-host">HOST</label>
            <input id="tcp-host" type="text" class="input" placeholder="192.168.1.42" bind:value={tcpHost} />
          </div>
          <div class="field-row">
            <label for="tcp-port-conn">PORT</label>
            <input id="tcp-port-conn" type="number" min="1" max="65535" class="input narrow" bind:value={tcpPort} />
          </div>
        {/if}
        <div class="actions">
          <Button variant="primary" onclick={saveTransportConfig} disabled={transportSaving}>
            {transportSaving ? 'SAVING...' : 'SAVE'}
          </Button>
          {#if transportMode === 'tcp'}
            <Button variant="secondary" onclick={connectTcp}>CONNECT</Button>
          {/if}
          {#if transportSaved}
            <span class="save-ok">SAVED — RESTART BACKEND TO APPLY</span>
          {/if}
        </div>
        {#if transportError}<div class="err">{transportError}</div>{/if}
      </div>
    </Panel>

    {#if connection.isConnected}
      <Panel title="ACTIVE.CONNECTION" idx="02">
        {#snippet right()}<span class="accent">● CONNECTED</span>{/snippet}
        <div class="form">
          <div class="info-row">
            <span class="k">DEVICE</span>
            <span class="v">{connection.status.device_name ?? 'Unknown'}</span>
          </div>
          {#if connection.status.device_id}
            <div class="info-row">
              <span class="k">ID</span>
              <span class="v id">{connection.status.device_id}</span>
            </div>
          {/if}
          {#if connection.status.connected_since}
            <div class="info-row">
              <span class="k">UPTIME</span>
              <span class="v">{new Date(connection.status.connected_since).toLocaleString()}</span>
            </div>
          {/if}
          <div class="actions">
            <Button variant="secondary" onclick={handleDisconnect}>DISCONNECT</Button>
            <Button variant="secondary" onclick={handleForgetBond} disabled={forgettingBond}>
              {forgettingBond ? 'REMOVING...' : 'FORGET BOND'}
            </Button>
            {#if bondForgotten}<span class="save-ok">BOND REMOVED</span>{/if}
          </div>
          <p class="hint">Disconnecting clears the saved device. You will need to re-pair on next startup.</p>
          <p class="hint">
            FORGET BOND removes the Bluetooth pairing keys on the host (Linux/BlueZ). Use this after a Meshtastic
            factory reset if you see <code class="inline-cmd">Service discovery timed out</code> in the logs.
          </p>
        </div>
      </Panel>
    {:else if connection.status.state === 'connecting' || connection.status.state === 'scanning'}
      <Panel title="CONNECTING" idx="02">
        {#snippet right()}<span class="accent pulse">◐ {connection.status.state.toUpperCase()}</span>{/snippet}
        <div class="form">
          <div class="connect-progress">
            <div class="spinner" aria-hidden="true"></div>
            <div class="connect-msg">
              <span class="connect-head">Opening Bluetooth link…</span>
              {#if connection.status.device_id}
                <span class="v id">{connection.status.device_id}</span>
              {/if}
            </div>
          </div>
          <p class="hint">
            Establishing GATT connection and running the Meshtastic config handshake. This normally takes a few
            seconds.
          </p>
          <div class="actions">
            <Button variant="primary" onclick={handleCancelAndForget} disabled={cancelling}>
              {cancelling ? 'CANCELLING...' : 'CANCEL'}
            </Button>
            {#if bondForgotten}<span class="save-ok">BOND REMOVED</span>{/if}
          </div>
          <p class="hint">
            CANCEL offers to also wipe the Bluetooth pairing keys — useful if the node has been factory-reset and
            the handshake keeps timing out.
          </p>
        </div>
      </Panel>
    {:else if connection.status.state === 'reconnecting'}
      {@const attempts = connection.status.reconnect_attempts ?? 0}
      {@const stuck = attempts >= 3}
      <Panel title="RECONNECTING" idx="02">
        {#snippet right()}
          <span class={stuck ? 'alert' : 'accent'}>
            {stuck ? '⚠ ATTEMPT' : '◐ ATTEMPT'} {attempts}
          </span>
        {/snippet}
        <div class="form">
          <div class="connect-progress">
            <div class="spinner" class:stuck aria-hidden="true"></div>
            <div class="connect-msg">
              <span class="connect-head">
                {stuck ? 'Stuck reconnecting' : 'Reconnecting to previously paired device…'}
              </span>
              {#if connection.status.device_id}
                <span class="v id">{connection.status.device_id}</span>
              {/if}
            </div>
          </div>

          {#if stuck}
            <div class="stuck-box">
              <p class="stuck-head">// {attempts} FAILED ATTEMPTS — BOND LIKELY STALE</p>
              <p class="hint">
                The backend keeps hitting <code class="inline-cmd">Service discovery timed out</code>. This usually
                means the Meshtastic node was factory-reset but BlueZ still holds the old pairing keys. Click
                CANCEL and accept the bond-wipe prompt, then scan &amp; reconnect.
              </p>
            </div>
          {:else}
            <p class="hint">
              The backend is reconnecting automatically. Backoff doubles each attempt, capped at 60s. Click CANCEL
              to stop — you'll get a prompt to also wipe the Bluetooth pairing keys.
            </p>
          {/if}

          <div class="actions">
            <Button variant="primary" onclick={handleCancelAndForget} disabled={cancelling}>
              {cancelling ? 'CANCELLING...' : 'CANCEL'}
            </Button>
            {#if bondForgotten}<span class="save-ok">BOND REMOVED — NOW SCAN &amp; CONNECT</span>{/if}
          </div>
        </div>
      </Panel>
    {:else if selectedDeviceId}
      <Panel title="PAIR.DEVICE" idx="02">
        <div class="form">
          <div class="info-row">
            <span class="k">DEVICE</span>
            <span class="v">{selectedDevice?.name ?? 'Unknown'}</span>
          </div>
          <div class="info-row">
            <span class="k">ID</span>
            <span class="v id">{selectedDeviceId}</span>
          </div>
          {#if selectedDevice?.rssi != null}
            <div class="info-row">
              <span class="k">SIGNAL</span>
              <span class="v">{formatRssi(selectedDevice.rssi)}</span>
            </div>
          {/if}

          <div class="pin-section">
            <label for="pin-input">PIN CODE (IF REQUIRED)</label>
            <input
              id="pin-input"
              type="text"
              class="input pin"
              placeholder="000000"
              maxlength="6"
              inputmode="numeric"
              bind:value={pin}
            />
          </div>
          <div class="actions">
            <Button variant="secondary" onclick={() => (selectedDeviceId = null)}>BACK</Button>
            <Button variant="primary" onclick={handleConnect}>CONNECT</Button>
          </div>
        </div>
      </Panel>
    {:else if transportMode === 'ble'}
      <Panel title="BLUETOOTH.DEVICE" idx="02" sub="NOT CONNECTED">
        <p class="hint">
          Scan for nearby Meshtastic devices and select one to pair with. The backend will remember the device and
          auto-connect on restart.
        </p>
        <div class="actions">
          <Button variant="primary" onclick={handleScan} disabled={connection.scanning}>
            {connection.scanning ? 'SCANNING...' : 'SCAN FOR DEVICES'}
          </Button>
        </div>
        {#if connection.scanning}
          <p class="scan-status">// SCANNING FOR MESHTASTIC DEVICES (10S)...</p>
        {/if}
        {#if connection.devices.length > 0}
          <div class="device-list">
            <div class="device-list-head">
              <span>DEVICE</span>
              <span>SIGNAL</span>
              <span></span>
            </div>
            {#each connection.devices as device (device.id)}
              <button class="device-row" onclick={() => selectDevice(device.id)}>
                <div class="device-info">
                  <span class="device-name">{device.name ?? 'Unknown Device'}</span>
                  <span class="device-id">{device.id}</span>
                </div>
                <span class="rssi">{formatRssi(device.rssi)}</span>
                <span class="select-arrow">SELECT ›</span>
              </button>
            {/each}
          </div>
        {:else if !connection.scanning}
          <p class="empty">// NO DEVICES FOUND</p>
        {/if}
      </Panel>

      <Panel title="NOTES" idx="03">
        <ul class="notes">
          <li>Disconnect the Meshtastic phone app first — only one BLE client at a time.</li>
          <li>On macOS, grant Bluetooth permission to your terminal in System Settings.</li>
          <li>Once paired, the backend reconnects automatically on restart.</li>
        </ul>
      </Panel>
    {/if}

    <Panel title="AUTO.TRACEROUTE" idx="04" sub={tracerouteEnabled ? 'ENABLED' : 'DISABLED'}>
      <p class="hint">
        Periodically sends traceroute requests to all active nodes to map mesh topology and link quality. Runs every
        30 minutes with 10 second spacing between nodes.
      </p>
      <div class="form">
        <div class="toggle-row">
          <label for="tr-enabled">ENABLED</label>
          <button
            id="tr-enabled"
            class="toggle"
            class:on={tracerouteEnabled}
            onclick={() => (tracerouteEnabled = !tracerouteEnabled)}
            aria-label="Toggle auto traceroute"
          >
            <span class="toggle-knob"></span>
          </button>
        </div>
        <div class="actions">
          <Button variant="primary" onclick={saveTracerouteConfig} disabled={tracerouteSaving}>
            {tracerouteSaving ? 'SAVING...' : 'SAVE'}
          </Button>
          {#if tracerouteSaved}<span class="save-ok">SAVED</span>{/if}
        </div>
      </div>
    </Panel>

    <Panel title="IRC.GATEWAY" idx="05" sub={ircEnabled ? 'ENABLED' : 'DISABLED'}>
      <p class="hint">
        The IRC gateway lets you connect with any IRC client (irssi, weechat, HexChat) to chat on the mesh.
        Meshtastic channels map to IRC channels, nodes appear as users.
      </p>
      <div class="form">
        <div class="toggle-row">
          <label for="irc-enabled">ENABLED</label>
          <button
            id="irc-enabled"
            class="toggle"
            class:on={ircEnabled}
            onclick={() => (ircEnabled = !ircEnabled)}
            aria-label="Toggle IRC gateway"
          >
            <span class="toggle-knob"></span>
          </button>
        </div>
        <div class="field-row">
          <label for="irc-port">PORT</label>
          <input id="irc-port" type="number" min="1024" max="65535" class="input narrow" bind:value={ircPort} disabled={!ircEnabled} />
        </div>
        <div class="toggle-row">
          <label for="irc-auth">REQUIRE AUTH</label>
          <button
            id="irc-auth"
            class="toggle"
            class:on={ircRequireAuth}
            onclick={() => (ircRequireAuth = !ircRequireAuth)}
            aria-label="Require IRC authentication"
            disabled={!ircEnabled}
          >
            <span class="toggle-knob"></span>
          </button>
        </div>
        <p class="hint">
          When enabled, IRC clients must send <code class="inline-cmd">PASS &lt;api-token&gt;</code> during
          registration. The token needs the <code class="inline-cmd">send</code> scope.
        </p>
        <div class="actions">
          <Button variant="primary" onclick={saveIrcConfig} disabled={ircSaving}>
            {ircSaving ? 'SAVING...' : 'SAVE'}
          </Button>
          {#if ircSaved}<span class="save-ok">SAVED</span>{/if}
        </div>
        {#if ircError}<div class="err">{ircError}</div>{/if}
      </div>

      {#if ircEnabled}
        <div class="connect-info">
          <span class="k">CONNECT WITH</span>
          <code class="cmd">/connect localhost {ircPort}</code>
        </div>
      {/if}

      <div class="subsection">
        <div class="subhead">
          <span>NICKLIST CLEANUP</span>
          <span class="status">{nicklistEnabled ? 'ENABLED' : 'DISABLED'}</span>
        </div>
        <p class="hint">
          With cleanup enabled, a node only appears in an IRC channel's nicklist if it has sent a text message on
          that channel within the last N days.
        </p>
        <div class="form">
          <div class="toggle-row">
            <label for="nl-enabled">ENABLED</label>
            <button
              id="nl-enabled"
              class="toggle"
              class:on={nicklistEnabled}
              onclick={() => (nicklistEnabled = !nicklistEnabled)}
              aria-label="Toggle nicklist cleanup"
            >
              <span class="toggle-knob"></span>
            </button>
          </div>
          <div class="field-row">
            <label for="nl-ttl">TTL (DAYS)</label>
            <input id="nl-ttl" type="number" min="1" max="365" class="input narrow" bind:value={nicklistTtlDays} disabled={!nicklistEnabled} />
          </div>
          <div class="actions">
            <Button variant="primary" onclick={saveNicklistConfig} disabled={nicklistSaving}>
              {nicklistSaving ? 'SAVING...' : 'SAVE'}
            </Button>
            <Button variant="secondary" onclick={runNicklistCleanup} disabled={nicklistCleaning}>
              {nicklistCleaning ? 'CLEANING...' : 'CLEAN NOW'}
            </Button>
            {#if nicklistSaved}<span class="save-ok">SAVED</span>{/if}
            {#if nicklistCleaned}<span class="save-ok">CLEANUP SENT</span>{/if}
          </div>
        </div>
      </div>
    </Panel>

    <Panel title="API.TOKENS" idx="06" sub={`${tokens.filter((t) => !t.revoked_at).length} ACTIVE`}>
      <p class="hint">
        Bearer tokens for external bots and integrations. Use them as
        <code class="inline-cmd">Authorization: Bearer &lt;token&gt;</code> against
        <code class="inline-cmd">/api/v1/*</code>, or as an IRC <code class="inline-cmd">PASS</code>
        when IRC auth is enabled. The plaintext is shown once — save it immediately.
      </p>

      {#if createdPlaintext}
        <div class="token-reveal">
          <div class="subhead">
            <span>NEW TOKEN — COPY NOW, IT WON'T BE SHOWN AGAIN</span>
          </div>
          <div class="cmd-box">
            <code class="cmd-text">{createdPlaintext}</code>
            <Button variant="secondary" onclick={copyCreatedToken}>
              {createdCopied ? 'COPIED' : 'COPY'}
            </Button>
          </div>
          <div class="actions">
            <Button variant="primary" onclick={dismissCreatedToken}>I HAVE SAVED IT</Button>
          </div>
        </div>
      {/if}

      <div class="subsection">
        <div class="subhead">
          <span>CREATE TOKEN</span>
        </div>
        <div class="form">
          <div class="field-row wide">
            <label for="tok-label">LABEL</label>
            <input
              id="tok-label"
              type="text"
              class="input"
              placeholder="e.g. weather-bot"
              bind:value={newTokenLabel}
              disabled={newTokenCreating}
            />
          </div>
          <div class="field-row">
            <span class="field-heading">SCOPES</span>
            <div class="scope-row">
              <label class="scope-check">
                <input type="checkbox" bind:checked={newTokenScopes.read} disabled={newTokenCreating} />
                <span>READ</span>
              </label>
              <label class="scope-check">
                <input type="checkbox" bind:checked={newTokenScopes.send} disabled={newTokenCreating} />
                <span>SEND</span>
              </label>
              <label class="scope-check">
                <input type="checkbox" bind:checked={newTokenScopes.admin} disabled={newTokenCreating} />
                <span>ADMIN</span>
              </label>
            </div>
          </div>
          <div class="field-row wide">
            <label for="tok-channels">CHANNELS (BLANK = ALL)</label>
            <input
              id="tok-channels"
              type="text"
              class="input"
              placeholder="e.g. 0,2 — only these indices may be written to"
              bind:value={newTokenChannelsStr}
              disabled={newTokenCreating}
            />
          </div>
          <div class="actions">
            <Button variant="primary" onclick={createToken} disabled={newTokenCreating}>
              {newTokenCreating ? 'CREATING...' : 'CREATE TOKEN'}
            </Button>
          </div>
        </div>
      </div>

      {#if tokens.length > 0}
        <div class="token-list">
          <div class="token-head">
            <span>LABEL</span>
            <span>PREFIX</span>
            <span>SCOPES</span>
            <span>CHANNELS</span>
            <span>LAST USED</span>
            <span></span>
          </div>
          {#each tokens as t (t.id)}
            <div class="token-row" class:revoked={t.revoked_at}>
              <span class="tok-label">{t.label}</span>
              <span class="tok-prefix">{t.token_prefix}…</span>
              <span class="tok-scopes">{t.scopes.join(', ')}</span>
              <span class="tok-channels">{formatChannels(t.channels)}</span>
              <span class="tok-used">{formatTimestamp(t.last_used_at)}</span>
              <span class="tok-action">
                {#if t.revoked_at}
                  <span class="revoked-tag">REVOKED</span>
                {:else}
                  <button class="revoke-btn" onclick={() => revokeToken(t.id)}>REVOKE</button>
                {/if}
              </span>
            </div>
          {/each}
        </div>
      {:else}
        <p class="empty">// NO TOKENS YET</p>
      {/if}

      {#if tokensError}<div class="err">{tokensError}</div>{/if}
    </Panel>

    <Panel title="TCP.PROXY" idx="07" sub={tcpProxyEnabled ? 'ENABLED' : 'DISABLED'}>
      <p class="hint">
        Exposes the Meshtastic stream protocol over TCP so the official Meshtastic app (or any stream-protocol
        client) can connect while the backend keeps ingesting data.
      </p>
      <p class="hint warn">// WARNING: grants full device control to anyone on your network. Firewall the port.</p>
      <div class="form">
        <div class="toggle-row">
          <label for="tcp-enabled">ENABLED</label>
          <button
            id="tcp-enabled"
            class="toggle"
            class:on={tcpProxyEnabled}
            onclick={() => (tcpProxyEnabled = !tcpProxyEnabled)}
            aria-label="Toggle TCP proxy"
          >
            <span class="toggle-knob"></span>
          </button>
        </div>
        <div class="field-row">
          <label for="tcp-port">PORT</label>
          <input id="tcp-port" type="number" min="1024" max="65535" class="input narrow" bind:value={tcpProxyPort} disabled={!tcpProxyEnabled} />
        </div>
        <div class="actions">
          <Button variant="primary" onclick={saveTcpProxyConfig} disabled={tcpProxySaving}>
            {tcpProxySaving ? 'SAVING...' : 'SAVE'}
          </Button>
          {#if tcpProxySaved}<span class="save-ok">SAVED — RESTART BACKEND TO APPLY</span>{/if}
        </div>
        {#if tcpProxyError}<div class="err">{tcpProxyError}</div>{/if}
      </div>
      {#if tcpProxyEnabled}
        <div class="connect-info">
          <span class="k">CONNECT FROM APP</span>
          <code class="cmd">&lt;host&gt;:{tcpProxyPort}</code>
        </div>
      {/if}
    </Panel>

    <Panel title="OFFLINE.BASEMAP" idx="08" sub={tileStatus?.present ? 'INSTALLED' : 'NOT INSTALLED'}>
      <p class="hint">
        Downloads a vector basemap for the chosen bounding box from a source PMTiles URL (e.g. Protomaps daily
        build). The subset is saved locally so the map works without internet.
      </p>

      {#if tileStatus}
        <div class="info-row">
          <span class="k">FILE</span>
          <span class="v id">{tileStatus.path}</span>
        </div>
        <div class="info-row">
          <span class="k">SIZE</span>
          <span class="v">{fmtBytes(tileStatus.size_bytes)}</span>
        </div>
        {#if tileStatus.bbox}
          <div class="info-row">
            <span class="k">BBOX</span>
            <span class="v">{tileStatus.bbox.map((v) => v.toFixed(3)).join(', ')}</span>
          </div>
        {/if}
        {#if tileStatus.downloaded_at}
          <div class="info-row">
            <span class="k">UPDATED</span>
            <span class="v">{new Date(tileStatus.downloaded_at).toLocaleString()}</span>
          </div>
        {/if}
      {/if}

      <div class="form">
        <div class="field-row wide">
          <label for="tile-url">SOURCE URL</label>
          <input
            id="tile-url"
            type="url"
            class="input"
            placeholder="https://build.protomaps.com/YYYYMMDD.pmtiles"
            bind:value={tileSourceUrl}
            disabled={tileStatus?.job_active}
          />
        </div>
        <div class="bbox-grid">
          <label for="bbox-min-lat">MIN LAT</label>
          <input id="bbox-min-lat" type="number" step="0.001" class="input bbox-input" bind:value={tileMinLat} disabled={tileStatus?.job_active} />
          <label for="bbox-min-lon">MIN LON</label>
          <input id="bbox-min-lon" type="number" step="0.001" class="input bbox-input" bind:value={tileMinLon} disabled={tileStatus?.job_active} />
          <label for="bbox-max-lat">MAX LAT</label>
          <input id="bbox-max-lat" type="number" step="0.001" class="input bbox-input" bind:value={tileMaxLat} disabled={tileStatus?.job_active} />
          <label for="bbox-max-lon">MAX LON</label>
          <input id="bbox-max-lon" type="number" step="0.001" class="input bbox-input" bind:value={tileMaxLon} disabled={tileStatus?.job_active} />
        </div>
        <div class="field-row">
          <label for="tile-zoom">MAX ZOOM</label>
          <input id="tile-zoom" type="number" min="0" max="16" class="input narrow" bind:value={tileMaxZoom} disabled={tileStatus?.job_active} />
        </div>
        <div class="actions">
          {#if tileStatus?.job_active}
            <Button variant="secondary" onclick={cancelTileDownload}>CANCEL</Button>
          {:else}
            <Button variant="primary" onclick={startTileDownload}>DOWNLOAD</Button>
            <Button variant="secondary" onclick={useBboxFromNodes}>USE NODE BBOX</Button>
          {/if}
        </div>

        {#if tileProgress && tileStatus?.job_active}
          <div class="progress">
            <div class="progress-bar"><div class="progress-fill" style:width="{progressPct}%"></div></div>
            <span class="progress-label">
              {tileProgress.phase.toUpperCase()} · {tileProgress.done} / {tileProgress.total} ({progressPct}%)
            </span>
          </div>
        {/if}
        {#if tileError}<div class="err">{tileError}</div>{/if}
      </div>

      <div class="subsection">
        <div class="subhead">
          <span>OR UPLOAD A PRE-BUILT FILE</span>
        </div>
        <p class="hint">
          Useful when the host can't address huge source archives (32-bit ARM). Build
          <code class="inline-cmd">basemap.pmtiles</code> on your laptop, then upload it here.
        </p>
        <div class="cmd-box">
          <code class="cmd-text">{extractCommand()}</code>
          <Button variant="secondary" onclick={copyExtractCommand}>{cmdCopied ? 'COPIED' : 'COPY'}</Button>
        </div>
        <div class="form">
          <input type="file" accept=".pmtiles,application/octet-stream" onchange={onFilePick} disabled={uploading} />
          <div class="actions">
            <Button variant="primary" onclick={uploadBasemap} disabled={!uploadFile || uploading}>
              {uploading ? `UPLOADING ${uploadPct}%` : 'UPLOAD'}
            </Button>
            {#if uploadFile}
              <span class="hint mono">{uploadFile.name} · {fmtBytes(uploadFile.size)}</span>
            {/if}
          </div>
          {#if uploading}
            <div class="progress">
              <div class="progress-bar"><div class="progress-fill" style:width="{uploadPct}%"></div></div>
            </div>
          {/if}
        </div>
      </div>
    </Panel>

    {#if connection.error}
      <div class="error-bar">{connection.error}</div>
    {/if}
  </div>
</div>

<style>
  .page {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 12px;
  }
  .stack {
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-width: 820px;
  }

  /* Panels stretch, but inner content respects its natural height */
  .stack :global(.panel) { flex: 0 0 auto; }

  .form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .hint {
    font-family: var(--font-body);
    font-size: 12px;
    line-height: 1.55;
    color: var(--text-dim);
    margin: 4px 0 8px;
  }
  .hint.warn { color: var(--alert); }
  .hint.mono { font-family: var(--font-mono); font-size: 11px; }

  .info-row {
    display: grid;
    grid-template-columns: 120px 1fr;
    gap: 12px;
    align-items: center;
    font-family: var(--font-mono);
    font-size: 11px;
  }
  .k { color: var(--text-mute); letter-spacing: 1.5px; }
  .v { color: var(--accent); font-size: 12px; }
  .v.id { color: var(--text-dim); font-size: 10px; }

  .tabs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1px;
    background: var(--border);
  }
  .tab {
    padding: 8px;
    background: var(--panel);
    color: var(--text-dim);
    font-family: var(--font-mono);
    font-size: 11px;
    letter-spacing: 1.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .tab:hover { color: var(--text); }
  .tab.on {
    background: var(--panel-hi);
    color: var(--accent);
  }

  .field-row {
    display: grid;
    grid-template-columns: 120px 1fr;
    gap: 12px;
    align-items: center;
  }
  .field-row label {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
  }
  .field-row.wide { grid-template-columns: 1fr; gap: 6px; }
  .field-row.wide label { display: block; }

  .input {
    background: var(--bg);
    border: 1px solid var(--border);
    color: var(--text);
    font-family: var(--font-mono);
    font-size: 12px;
    padding: 6px 10px;
    outline: none;
    transition: border-color 0.15s;
    color-scheme: dark;
    width: 100%;
  }
  .input:focus { border-color: var(--accent); }
  .input:disabled { opacity: 0.4; cursor: not-allowed; }
  .input.narrow { max-width: 140px; }
  .input.pin {
    font-size: 18px;
    letter-spacing: 8px;
    text-align: center;
    max-width: 200px;
    padding: 10px;
  }

  .toggle-row {
    display: grid;
    grid-template-columns: 120px 1fr;
    gap: 12px;
    align-items: center;
  }
  .toggle-row label {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
  }
  .toggle {
    width: 40px;
    height: 20px;
    background: var(--panel-hi);
    border: 1px solid var(--border);
    padding: 1px;
    cursor: pointer;
    transition: background 0.15s, border-color 0.15s;
    justify-self: start;
  }
  .toggle.on {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 15%, transparent);
  }
  .toggle-knob {
    display: block;
    width: 16px;
    height: 16px;
    background: var(--text-mute);
    transition: transform 0.15s, background 0.15s;
  }
  .toggle.on .toggle-knob {
    transform: translateX(20px);
    background: var(--accent);
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
    flex-wrap: wrap;
  }
  .save-ok {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--accent);
    letter-spacing: 1.5px;
  }
  .err {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--critical);
    padding: 6px 10px;
    border: 1px solid var(--critical);
  }

  .accent { color: var(--accent); font-family: var(--font-mono); font-size: 10px; letter-spacing: 1.5px; }
  .alert { color: var(--alert); font-family: var(--font-mono); font-size: 10px; letter-spacing: 1.5px; }

  .scan-status {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-mute);
    margin: 6px 0;
  }

  .device-list { display: flex; flex-direction: column; }
  .device-list-head {
    display: grid;
    grid-template-columns: 1fr 80px 90px;
    gap: 12px;
    padding: 6px 10px;
    font-family: var(--font-mono);
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
    background: var(--panel-hi);
  }
  .device-row {
    display: grid;
    grid-template-columns: 1fr 80px 90px;
    gap: 12px;
    align-items: center;
    padding: 8px 10px;
    background: transparent;
    border: none;
    border-bottom: 1px solid var(--border);
    cursor: pointer;
    text-align: left;
    transition: background 0.15s;
  }
  .device-row:hover { background: var(--panel-hi); }
  .device-info { display: flex; flex-direction: column; gap: 2px; }
  .device-name { font-family: var(--font-body); color: var(--text); font-size: 12px; }
  .device-id { font-family: var(--font-mono); font-size: 10px; color: var(--text-mute); }
  .rssi { font-family: var(--font-mono); color: var(--accent-2); font-size: 12px; }
  .select-arrow { font-family: var(--font-mono); font-size: 10px; letter-spacing: 1.5px; color: var(--accent); text-align: right; }

  .empty {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-mute);
  }

  .notes {
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 0;
    margin: 0;
  }
  .notes li {
    padding-left: 16px;
    position: relative;
    font-family: var(--font-body);
    font-size: 12px;
    color: var(--text-dim);
  }
  .notes li::before {
    content: '>';
    position: absolute;
    left: 0;
    color: var(--accent);
    font-family: var(--font-mono);
  }

  .connect-info {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 10px;
    background: var(--panel-hi);
    margin-top: 6px;
  }
  .cmd {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--accent);
  }

  .subsection {
    margin-top: 12px;
    padding: 10px 12px;
    background: var(--panel-hi);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .subhead {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1.5px;
    color: var(--text-mute);
  }
  .subhead .status { color: var(--text-dim); }

  .bbox-grid {
    display: grid;
    grid-template-columns: 70px 1fr 70px 1fr;
    gap: 8px 12px;
    align-items: center;
  }
  .bbox-grid label {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
  }
  .bbox-input { width: 100%; }

  .progress {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 4px;
  }
  .progress-bar {
    height: 4px;
    background: var(--panel-hi);
  }
  .progress-fill {
    height: 100%;
    background: var(--accent);
    transition: width 0.2s;
  }
  .progress-label {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-mute);
    letter-spacing: 1px;
  }

  .cmd-box {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    background: var(--bg);
    border: 1px solid var(--border);
    overflow: hidden;
  }
  .cmd-text {
    flex: 1;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--accent);
    white-space: nowrap;
    overflow-x: auto;
  }
  .inline-cmd {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--accent);
  }

  .error-bar {
    background: var(--critical);
    color: var(--bg);
    padding: 8px 12px;
    font-family: var(--font-mono);
    font-size: 12px;
  }

  .field-heading {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
  }
  .scope-row {
    display: flex;
    gap: 16px;
    align-items: center;
  }
  .scope-check {
    display: flex;
    align-items: center;
    gap: 6px;
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-dim);
    letter-spacing: 1.5px;
    cursor: pointer;
  }
  .scope-check input[type='checkbox'] { accent-color: var(--accent); }

  .token-reveal {
    margin-top: 10px;
    padding: 10px 12px;
    background: color-mix(in srgb, var(--accent) 8%, var(--panel-hi));
    border-left: 2px solid var(--accent);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .token-list {
    display: flex;
    flex-direction: column;
    margin-top: 12px;
  }
  .token-head, .token-row {
    display: grid;
    grid-template-columns: 1.4fr 1.1fr 0.9fr 0.9fr 1.2fr 0.6fr;
    gap: 10px;
    align-items: center;
    padding: 6px 10px;
    font-family: var(--font-mono);
    font-size: 11px;
  }
  .token-head {
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
    background: var(--panel-hi);
  }
  .token-row {
    border-bottom: 1px solid var(--border);
    color: var(--text);
  }
  .token-row.revoked { opacity: 0.45; }
  .tok-label { color: var(--text); }
  .tok-prefix { color: var(--accent); font-size: 10px; }
  .tok-scopes { color: var(--accent-2); font-size: 10px; letter-spacing: 1px; }
  .tok-channels { color: var(--text-dim); font-size: 10px; }
  .tok-used { color: var(--text-mute); font-size: 10px; }
  .tok-action { text-align: right; }
  .revoke-btn {
    background: transparent;
    border: 1px solid var(--critical);
    color: var(--critical);
    font-family: var(--font-mono);
    font-size: 9px;
    letter-spacing: 1.5px;
    font-weight: 600;
    padding: 3px 8px;
    cursor: pointer;
    transition: background 0.15s;
  }
  .revoke-btn:hover { background: color-mix(in srgb, var(--critical) 18%, transparent); }
  .revoked-tag {
    font-size: 9px;
    letter-spacing: 1.5px;
    color: var(--text-mute);
  }

  .connect-progress {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 12px;
    background: var(--panel-hi);
  }
  .connect-msg {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .connect-head {
    font-family: var(--font-body);
    font-size: 13px;
    color: var(--text);
  }

  .spinner {
    width: 20px;
    height: 20px;
    border: 2px solid color-mix(in srgb, var(--accent) 25%, transparent);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.9s linear infinite;
    flex: 0 0 auto;
  }
  .spinner.stuck {
    border-color: color-mix(in srgb, var(--alert) 25%, transparent);
    border-top-color: var(--alert);
    animation-duration: 1.6s;
  }
  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .pulse { animation: pulse 1.2s ease-in-out infinite; }
  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.4; }
  }

  .stuck-box {
    padding: 10px 12px;
    background: color-mix(in srgb, var(--alert) 8%, var(--panel-hi));
    border-left: 2px solid var(--alert);
  }
  .stuck-head {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--alert);
    letter-spacing: 1.5px;
    margin: 0 0 6px;
  }

  input[type='file'] {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-dim);
  }
  input[type='file']::file-selector-button {
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1.5px;
    font-weight: 600;
    text-transform: uppercase;
    padding: 4px 10px;
    margin-right: 10px;
    background: transparent;
    border: 1px solid var(--border);
    color: var(--text-dim);
    cursor: pointer;
  }
  input[type='file']::file-selector-button:hover {
    color: var(--text);
    border-color: var(--border-hi);
  }
</style>
