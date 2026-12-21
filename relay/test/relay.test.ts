import { describe, expect, it } from "vitest";
import { RelayState } from "../src/hub";
import {
  INVITE_TTL_MS,
  MAX_MESSAGE_BYTES,
  MAX_TEXT_LEN,
  RATE_LIMIT_MAX_MSGS,
  parseClientMessage,
} from "../src/protocol";

describe("Frostfall relay", () => {
  it("creates invite and requires mutual acceptance before notes", () => {
    const hub = new RelayState();
    const now = 1_000;

    // Note before pairing is rejected.
    const early = hub.handle("alice", { type: "note", to_id: "bob", text: "hi" }, now);
    expect(early[0].message.type).toBe("error");

    // Alice creates invite; Bob requests pairing.
    const inv = hub.handle("alice", { type: "create_invite" }, now);
    if (inv[0].message.type !== "invite_created") throw new Error("expected invite_created");
    const code = inv[0].message.code;

    const req = hub.handle("bob", { type: "pair_request", code }, now + 1);
    expect(req).toEqual([{ to: "alice", message: { type: "pair_requested", from_id: "bob" } }]);

    // Alice accepts -> mutual pair established.
    const acc = hub.handle("alice", { type: "pair_accept", from_id: "bob", accept: true }, now + 2);
    expect(acc).toHaveLength(2);
    expect(acc.every((o) => o.message.type === "pair_established")).toBe(true);

    // Note now routes cleanly.
    const note = hub.handle("bob", { type: "note", to_id: "alice", text: "Merry Christmas!" }, now + 3);
    expect(note).toEqual([{ to: "alice", message: { type: "note", from_id: "bob", text: "Merry Christmas!" } }]);
  });

  it("rejects expired invite codes", () => {
    const hub = new RelayState();
    const inv = hub.handle("alice", { type: "create_invite" }, 0);
    if (inv[0].message.type !== "invite_created") throw new Error("expected invite_created");
    const expired = hub.handle("bob", { type: "pair_request", code: inv[0].message.code }, INVITE_TTL_MS + 1);
    expect(expired[0].message).toMatchObject({ type: "error", code: "invite_expired" });
  });

  it("enforces blocking and stops future messages", () => {
    const hub = new RelayState();
    const inv = hub.handle("alice", { type: "create_invite" }, 10);
    if (inv[0].message.type !== "invite_created") throw new Error("expected invite_created");
    hub.handle("bob", { type: "pair_request", code: inv[0].message.code }, 11);
    hub.handle("alice", { type: "pair_accept", from_id: "bob", accept: true }, 12);

    const blk = hub.handle("alice", { type: "block", peer_id: "bob" }, 13);
    expect(blk[0].message).toEqual({ type: "blocked", peer_id: "bob" });

    const after = hub.handle("bob", { type: "snowball", to_id: "alice", power: 50 }, 14);
    expect(after[0].message).toMatchObject({ type: "error", code: "not_friends" });
  });

  it("rate limits noisy connections", () => {
    const hub = new RelayState();
    for (let i = 0; i < RATE_LIMIT_MAX_MSGS; i++) {
      const res = hub.handle("spammer", { type: "ping" }, 1_000);
      expect(res[0].message.type).toBe("pong");
    }
    const limited = hub.handle("spammer", { type: "ping" }, 1_001);
    expect(limited[0].message).toMatchObject({ type: "error", code: "rate_limited" });
  });

  it("enforces message size and note text length caps", () => {
    const oversized = "a".repeat(MAX_MESSAGE_BYTES + 1);
    expect(parseClientMessage(oversized)).toMatchObject({ ok: false, code: "message_too_large" });

    const longText = JSON.stringify({
      v: 1,
      payload: { type: "note", to_id: "alice", text: "x".repeat(MAX_TEXT_LEN + 1) },
    });
    expect(parseClientMessage(longText)).toMatchObject({ ok: false, code: "text_too_long" });
  });
});
