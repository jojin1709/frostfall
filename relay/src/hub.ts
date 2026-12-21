import {
  INVITE_CODE_LEN,
  INVITE_TTL_MS,
  RATE_LIMIT_MAX_MSGS,
  RATE_LIMIT_WINDOW_MS,
  type ClientMessage,
  type ServerMessage,
} from "./protocol";

const ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

export interface Outbound {
  to: string;
  message: ServerMessage;
}

interface InviteRecord {
  ownerId: string;
  expiresAt: number;
}

interface RateBucket {
  windowStart: number;
  count: number;
}

/**
 * Pure relay logic shared by the Durable Object and unit tests.
 * Enforces invite TTL, mutual acceptance, block lists, and rate limits.
 */
export class RelayState {
  private invites = new Map<string, InviteRecord>();
  private pendingPairs = new Map<string, Set<string>>(); // target -> set of requesters
  private friends = new Map<string, Set<string>>(); // user -> set of accepted friends
  private blocked = new Map<string, Set<string>>(); // user -> set of blocked peers
  private rates = new Map<string, RateBucket>();

  generateCode(): string {
    let code = "";
    const bytes = new Uint8Array(INVITE_CODE_LEN);
    crypto.getRandomValues(bytes);
    for (let i = 0; i < INVITE_CODE_LEN; i++) {
      code += ALPHABET[bytes[i] % ALPHABET.length];
    }
    return code;
  }

  private checkRate(senderId: string, now: number): boolean {
    const bucket = this.rates.get(senderId);
    if (!bucket || now - bucket.windowStart >= RATE_LIMIT_WINDOW_MS) {
      this.rates.set(senderId, { windowStart: now, count: 1 });
      return true;
    }
    if (bucket.count >= RATE_LIMIT_MAX_MSGS) {
      return false;
    }
    bucket.count += 1;
    return true;
  }

  private isBlocked(a: string, b: string): boolean {
    return (this.blocked.get(a)?.has(b) ?? false) || (this.blocked.get(b)?.has(a) ?? false);
  }

  private areFriends(a: string, b: string): boolean {
    return (this.friends.get(a)?.has(b) ?? false) && (this.friends.get(b)?.has(a) ?? false);
  }

  private addFriendEdge(a: string, b: string): void {
    if (!this.friends.has(a)) this.friends.set(a, new Set());
    if (!this.friends.has(b)) this.friends.set(b, new Set());
    this.friends.get(a)!.add(b);
    this.friends.get(b)!.add(a);
  }

  private removeFriendEdge(a: string, b: string): void {
    this.friends.get(a)?.delete(b);
    this.friends.get(b)?.delete(a);
  }

  handle(senderId: string, msg: ClientMessage, now: number = Date.now()): Outbound[] {
    if (!this.checkRate(senderId, now)) {
      return [{ to: senderId, message: { type: "error", code: "rate_limited", message: "Too many messages" } }];
    }

    switch (msg.type) {
      case "ping":
        return [{ to: senderId, message: { type: "pong" } }];

      case "create_invite": {
        const code = this.generateCode();
        this.invites.set(code, { ownerId: senderId, expiresAt: now + INVITE_TTL_MS });
        return [{ to: senderId, message: { type: "invite_created", code, expires_in_secs: Math.floor(INVITE_TTL_MS / 1000) } }];
      }

      case "pair_request": {
        const invite = this.invites.get(msg.code);
        if (!invite || invite.expiresAt <= now) {
          this.invites.delete(msg.code);
          return [{ to: senderId, message: { type: "error", code: "invite_expired", message: "Invite code not found or expired" } }];
        }
        if (invite.ownerId === senderId) {
          return [{ to: senderId, message: { type: "error", code: "self_pair", message: "Cannot pair with yourself" } }];
        }
        if (this.isBlocked(senderId, invite.ownerId)) {
          return [{ to: senderId, message: { type: "error", code: "blocked", message: "Cannot reach peer" } }];
        }
        if (!this.pendingPairs.has(invite.ownerId)) {
          this.pendingPairs.set(invite.ownerId, new Set());
        }
        this.pendingPairs.get(invite.ownerId)!.add(senderId);
        return [{ to: invite.ownerId, message: { type: "pair_requested", from_id: senderId } }];
      }

      case "pair_accept": {
        const pending = this.pendingPairs.get(senderId);
        if (!pending?.has(msg.from_id)) {
          return [{ to: senderId, message: { type: "error", code: "no_pending_pair", message: "No pending request from peer" } }];
        }
        pending.delete(msg.from_id);
        if (!msg.accept || this.isBlocked(senderId, msg.from_id)) {
          return [{ to: msg.from_id, message: { type: "pair_declined", peer_id: senderId } }];
        }
        this.addFriendEdge(senderId, msg.from_id);
        return [
          { to: senderId, message: { type: "pair_established", peer_id: msg.from_id } },
          { to: msg.from_id, message: { type: "pair_established", peer_id: senderId } },
        ];
      }

      case "block": {
        if (!this.blocked.has(senderId)) this.blocked.set(senderId, new Set());
        this.blocked.get(senderId)!.add(msg.peer_id);
        this.removeFriendEdge(senderId, msg.peer_id);
        this.pendingPairs.get(senderId)?.delete(msg.peer_id);
        return [{ to: senderId, message: { type: "blocked", peer_id: msg.peer_id } }];
      }

      case "note": {
        if (!this.areFriends(senderId, msg.to_id) || this.isBlocked(senderId, msg.to_id)) {
          return [{ to: senderId, message: { type: "error", code: "not_friends", message: "Mutual acceptance required" } }];
        }
        return [{ to: msg.to_id, message: { type: "note", from_id: senderId, text: msg.text.trim() } }];
      }

      case "gift_train": {
        if (!this.areFriends(senderId, msg.to_id) || this.isBlocked(senderId, msg.to_id)) {
          return [{ to: senderId, message: { type: "error", code: "not_friends", message: "Mutual acceptance required" } }];
        }
        return [{ to: msg.to_id, message: { type: "gift_train", from_id: senderId, gift: msg.gift } }];
      }

      case "snowball": {
        if (!this.areFriends(senderId, msg.to_id) || this.isBlocked(senderId, msg.to_id)) {
          return [{ to: senderId, message: { type: "error", code: "not_friends", message: "Mutual acceptance required" } }];
        }
        return [{ to: msg.to_id, message: { type: "snowball", from_id: senderId, power: msg.power } }];
      }
    }
  }
}
