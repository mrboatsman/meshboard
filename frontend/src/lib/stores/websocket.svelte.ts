import type { WsEvent } from '$lib/types/websocket';

export class WebSocketManager {
  status = $state<'connecting' | 'connected' | 'disconnected' | 'error'>('disconnected');
  reconnectAttempts = $state(0);

  private url: string;
  private ws: WebSocket | null = null;
  private listeners = new Map<string, Set<(data: unknown) => void>>();
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private maxReconnectDelay = 30_000;
  private shouldReconnect = true;

  constructor(url: string) {
    this.url = url;
  }

  connect(): void {
    if (this.ws) {
      this.ws.close();
      this.ws = null;
    }

    this.status = 'connecting';

    const ws = new WebSocket(this.url);

    ws.onopen = () => {
      this.status = 'connected';
      this.reconnectAttempts = 0;
    };

    ws.onclose = () => {
      this.ws = null;
      this.status = 'disconnected';
      if (this.shouldReconnect) {
        this.scheduleReconnect();
      }
    };

    ws.onerror = () => {
      this.status = 'error';
    };

    ws.onmessage = (event: MessageEvent) => {
      try {
        const parsed = JSON.parse(event.data as string) as WsEvent;
        const handlers = this.listeners.get(parsed.type);
        if (handlers) {
          for (const cb of handlers) {
            cb(parsed.data);
          }
        }
      } catch {
        // Ignore malformed messages
      }
    };

    this.ws = ws;
  }

  disconnect(): void {
    this.shouldReconnect = false;
    if (this.reconnectTimer !== null) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    if (this.ws) {
      this.ws.close();
      this.ws = null;
    }
    this.status = 'disconnected';
  }

  send(msg: object): void {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify(msg));
    }
  }

  on(event: string, cb: (data: unknown) => void): () => void {
    let handlers = this.listeners.get(event);
    if (!handlers) {
      handlers = new Set();
      this.listeners.set(event, handlers);
    }
    handlers.add(cb);

    return () => {
      handlers!.delete(cb);
      if (handlers!.size === 0) {
        this.listeners.delete(event);
      }
    };
  }

  private scheduleReconnect(): void {
    const delay = Math.min(1000 * Math.pow(2, this.reconnectAttempts), this.maxReconnectDelay);
    this.reconnectTimer = setTimeout(() => {
      this.reconnectAttempts++;
      this.connect();
    }, delay);
  }

  destroy(): void {
    this.disconnect();
    this.listeners.clear();
  }
}
