# Plan - Phase 6: Relay and friends (v0.5)

Source: docs/PHASES.md Phase 6. Goal: deliver the shared versioned JSON protocol
(`crates/proto`), the Cloudflare Worker + Durable Object WebSocket relay
(`relay/`) with Hibernation API and strict safety caps, vitest tests, deploy
documentation, and the Age of Christmas design stub.

## Scope

In:
- `crates/proto/`: `#![forbid(unsafe_code)]`, versioned `ClientMessage` /
  `ServerMessage` serde JSON types (`pair_request`, `pair_accept`, `note`,
  `gift_train`, `snowball`, `block`, `error`, `ping`/`pong`), `MAX_MESSAGE_BYTES`,
  `MAX_TEXT_LEN`, `INVITE_CODE_LEN`, invite code validator, text cap validator,
  comprehensive unit tests.
- `relay/`: TypeScript Cloudflare Worker + Durable Object using WebSocket
  Hibernation API (`state.acceptWebSocket`), 6-char short-lived invite codes,
  mutual acceptance before messaging, block list, per-connection rate limit,
  message size cap, text length cap, `wrangler.toml`, `README.md`, `vitest`
  unit tests covering pairing, mutual accept, block, and rate limit.
- `docs/DESIGN_AGE_OF_CHRISTMAS.md`: design stub only (explicitly out of scope
  for implementation per `docs/PHASES.md`).

Safety / Privacy (AGENTS.md hard rules 9 & 10):
- Protocol carries ONLY friend-code messages (zero window titles, app names, or
  desktop contents).
- Mutual friend-code acceptance required before notes/gifts/snowballs route.
- Short-lived 6-char invite codes, block button, rate limit, size & text caps.

## Test plan
- `cargo test -p proto`: round-trip JSON, version check, invite code format,
  message size limit, text length limit, invalid payload rejection.
- `cd relay && npm run typecheck && npm test`: invite expiry, mutual accept,
  block enforcement, rate limiting, message/text size rejection.
