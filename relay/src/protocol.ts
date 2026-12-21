export const PROTOCOL_VERSION = 1;
export const MAX_MESSAGE_BYTES = 2048;
export const MAX_TEXT_LEN = 200;
export const INVITE_CODE_LEN = 6;
export const INVITE_TTL_MS = 15 * 60 * 1000;
export const RATE_LIMIT_WINDOW_MS = 10_000;
export const RATE_LIMIT_MAX_MSGS = 20;

export type GiftKind = "snowman" | "tree" | "cookie";

export type ClientMessage =
  | { type: "create_invite" }
  | { type: "pair_request"; code: string }
  | { type: "pair_accept"; from_id: string; accept: boolean }
  | { type: "note"; to_id: string; text: string }
  | { type: "gift_train"; to_id: string; gift: GiftKind }
  | { type: "snowball"; to_id: string; power: number }
  | { type: "block"; peer_id: string }
  | { type: "ping" };

export type ServerMessage =
  | { type: "invite_created"; code: string; expires_in_secs: number }
  | { type: "pair_requested"; from_id: string }
  | { type: "pair_established"; peer_id: string }
  | { type: "pair_declined"; peer_id: string }
  | { type: "note"; from_id: string; text: string }
  | { type: "gift_train"; from_id: string; gift: GiftKind }
  | { type: "snowball"; from_id: string; power: number }
  | { type: "blocked"; peer_id: string }
  | { type: "error"; code: string; message: string }
  | { type: "pong" };

export interface Envelope<T> {
  v: number;
  payload: T;
}

export function isValidInviteCode(code: string): boolean {
  return code.length === INVITE_CODE_LEN && /^[A-Z0-9]+$/.test(code);
}

export function encodeServerMessage(payload: ServerMessage): string {
  return JSON.stringify({ v: PROTOCOL_VERSION, payload });
}

export function parseClientMessage(raw: string):
  | { ok: true; message: ClientMessage }
  | { ok: false; code: string; message: string } {
  if (new TextEncoder().encode(raw).byteLength > MAX_MESSAGE_BYTES) {
    return { ok: false, code: "message_too_large", message: `Message exceeds ${MAX_MESSAGE_BYTES} bytes` };
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return { ok: false, code: "invalid_json", message: "Invalid JSON payload" };
  }
  if (!parsed || typeof parsed !== "object") {
    return { ok: false, code: "invalid_envelope", message: "Envelope must be an object" };
  }
  const env = parsed as Partial<Envelope<ClientMessage>>;
  if (env.v !== PROTOCOL_VERSION) {
    return { ok: false, code: "unsupported_version", message: `Expected protocol v${PROTOCOL_VERSION}` };
  }
  const msg = env.payload;
  if (!msg || typeof msg !== "object" || typeof msg.type !== "string") {
    return { ok: false, code: "invalid_payload", message: "Missing message type" };
  }
  if (msg.type === "pair_request" && (!msg.code || !isValidInviteCode(msg.code))) {
    return { ok: false, code: "invalid_invite_code", message: "Invite code must be 6 uppercase alphanumeric chars" };
  }
  if (msg.type === "note") {
    const text = typeof msg.text === "string" ? msg.text.trim() : "";
    if (!text) {
      return { ok: false, code: "empty_text", message: "Note text must not be empty" };
    }
    if ([...text].length > MAX_TEXT_LEN) {
      return { ok: false, code: "text_too_long", message: `Note exceeds ${MAX_TEXT_LEN} characters` };
    }
  }
  return { ok: true, message: msg };
}
