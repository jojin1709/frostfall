# Frostfall Relay

Optional, lightweight **Cloudflare Worker + Durable Object** WebSocket relay
for Frostfall's friend features (notes, gift trains, snowballs).

## Safety & Privacy
- Uses the **WebSocket Hibernation API** (`state.acceptWebSocket`) so idle
  connections cost minimal resources.
- **Short-lived 6-character invite codes** (15 min TTL).
- **Mutual acceptance required** before any note, gift, or snowball is routed.
- **Block list**, **per-connection rate limit** (20 msgs / 10 s), **2 KB
  message cap**, and **200-char text cap**.
- Never accepts or forwards window titles, app names, or desktop content.

## Local Development & Tests
```sh
cd relay
npm install
npm run typecheck
npm test
npm run dev
```

## Deploy
```sh
wrangler login
npm run deploy
```

## Cloudflare Free-Tier Notes
- Workers Free plan provides generous daily request quotas and Durable Object
  SQLite/WebSocket Hibernation support; check current limits at
  https://developers.cloudflare.com/workers/platform/limits/ before scaling.
