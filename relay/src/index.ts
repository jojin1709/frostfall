import { RelayState } from "./hub";
import { encodeServerMessage, parseClientMessage } from "./protocol";

export interface Env {
  RELAY_HUB: DurableObjectNamespace;
}

/**
 * Cloudflare Worker entry point. Upgrades `/ws?id=<peer_id>` to a WebSocket
 * handled by the singleton `RelayHub` Durable Object using the WebSocket
 * Hibernation API (`state.acceptWebSocket`).
 */
export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    if (url.pathname === "/health") {
      return Response.json({ ok: true, service: "frostfall-relay" });
    }
    if (url.pathname === "/ws") {
      const id = env.RELAY_HUB.idFromName("global");
      return env.RELAY_HUB.get(id).fetch(request);
    }
    return new Response("Not Found", { status: 404 });
  },
};

export class RelayHub {
  private hub = new RelayState();
  private sockets = new Map<string, WebSocket>();

  constructor(private state: DurableObjectState) {
    // Rehydrate active WebSocket tags after hibernation wakeups.
    for (const ws of this.state.getWebSockets()) {
      const tags = this.state.getTags(ws);
      if (tags[0]) this.sockets.set(tags[0], ws);
    }
  }

  async fetch(request: Request): Promise<Response> {
    if (request.headers.get("Upgrade") !== "websocket") {
      return new Response("Expected WebSocket", { status: 426 });
    }
    const url = new URL(request.url);
    const peerId = url.searchParams.get("id")?.trim() || crypto.randomUUID();
    const pair = new WebSocketPair();
    const [client, server] = Object.values(pair);
    this.state.acceptWebSocket(server, [peerId]);
    this.sockets.set(peerId, server);
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(ws: WebSocket, raw: string | ArrayBuffer): Promise<void> {
    const peerId = this.state.getTags(ws)[0];
    if (!peerId) return;
    if (typeof raw !== "string") {
      ws.send(encodeServerMessage({ type: "error", code: "text_only", message: "Binary frames rejected" }));
      return;
    }
    const parsed = parseClientMessage(raw);
    if (!parsed.ok) {
      ws.send(encodeServerMessage({ type: "error", code: parsed.code, message: parsed.message }));
      return;
    }
    const outbound = this.hub.handle(peerId, parsed.message);
    for (const out of outbound) {
      const target = this.sockets.get(out.to);
      if (target && target.readyState === WebSocket.OPEN) {
        target.send(encodeServerMessage(out.message));
      }
    }
  }

  async webSocketClose(ws: WebSocket): Promise<void> {
    const peerId = this.state.getTags(ws)[0];
    if (peerId && this.sockets.get(peerId) === ws) {
      this.sockets.delete(peerId);
    }
  }
}
