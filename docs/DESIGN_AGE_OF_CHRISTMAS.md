# Age of Christmas - Design Stub

Status: **Design only (out of scope for Phase 6)** per `docs/PHASES.md`.

## Concept
A lightweight, optional winter lane-defense mini-game between Frostfall friends
(or vs. a simple local AI). Players spend regenerating "snow energy" to send
snowmen, reindeer, or gingerbread defenders down a single snowy lane against
waves of playful Yeti raiders.

## Core Loop
- Single screen window spawned on demand (never inside the click-through overlay).
- Fixed 30 Hz deterministic simulation living in a future `crates/aoc_sim` crate.
- Match state synced over the existing `crates/proto` + Cloudflare relay channel
  using compact turn/command events (never raw frame state).

## Unit Archetypes (Planned)
- **Snowman** — low cost, steady frontline blocker.
- **Reindeer** — fast dasher that pushes raiders back.
- **Elf Archer** — ranged snowball thrower.
- **Yeti** — heavy boss/raider unit (CPU or opposing player).

## Non-Goals
- No matchmaking server, no leaderboards, no microtransactions, no WebView.
