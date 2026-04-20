import type { DeviceStatus, ConnectionState } from '$lib/types/mesh';

const API_BASE = '';

export interface ScannedDevice {
  id: string;
  name: string | null;
  rssi: number | null;
}

export class ConnectionStore {
  status = $state<DeviceStatus>({
    state: 'disconnected',
    device_id: null,
    device_name: null,
    connected_since: null,
    reconnect_attempts: 0,
  });

  devices = $state<ScannedDevice[]>([]);
  scanning = $state(false);
  error = $state<string | null>(null);

  get state(): ConnectionState {
    return this.status.state;
  }

  get isConnected(): boolean {
    return this.status.state === 'connected';
  }

  /** Fetch the current BLE status from the backend (for initial load). */
  async fetchStatus(): Promise<void> {
    try {
      const res = await fetch(`${API_BASE}/api/status`);
      if (res.ok) {
        const { data } = await res.json();
        this.status = data;
      }
    } catch {
      // Backend not reachable — stay disconnected
    }
  }

  update(newStatus: DeviceStatus): void {
    this.status = newStatus;
  }

  async connect(deviceId: string, pin?: string): Promise<void> {
    this.error = null;
    try {
      const res = await fetch(`${API_BASE}/api/connect`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ device_address: deviceId, pin: pin ?? null }),
      });
      if (!res.ok) {
        const body = await res.json().catch(() => ({}));
        this.error = body.error ?? `Connect failed (${res.status})`;
      }
    } catch (e) {
      this.error = `Connection error: ${e}`;
    }
  }

  async disconnect(): Promise<void> {
    this.error = null;
    try {
      await fetch(`${API_BASE}/api/disconnect`, { method: 'POST' });
    } catch (e) {
      this.error = `Disconnect error: ${e}`;
    }
  }

  /** Remove the BlueZ bond for the current device. Linux-only. */
  async forgetBond(deviceId?: string): Promise<boolean> {
    this.error = null;
    try {
      const res = await fetch(`${API_BASE}/api/ble/forget-bond`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(deviceId ? { device_id: deviceId } : {}),
      });
      if (!res.ok) {
        const body = await res.json().catch(() => ({}));
        this.error = body.error ?? `Forget bond failed (${res.status})`;
        return false;
      }
      return true;
    } catch (e) {
      this.error = `Forget bond error: ${e}`;
      return false;
    }
  }

  async scan(): Promise<ScannedDevice[]> {
    this.error = null;
    this.scanning = true;
    try {
      const res = await fetch(`${API_BASE}/api/scan`);
      if (!res.ok) {
        const body = await res.json().catch(() => ({}));
        this.error = body.error ?? `Scan failed (${res.status})`;
        return [];
      }
      const json = await res.json();
      this.devices = json.data ?? [];
      return this.devices;
    } catch (e) {
      this.error = `Scan error: ${e}`;
      return [];
    } finally {
      this.scanning = false;
    }
  }
}
