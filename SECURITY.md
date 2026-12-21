# Security Policy

## Reporting a Vulnerability
If you discover a security or privacy issue in Frostfall or the relay, please
email **jojinn1709@gmail.com** with a clear description and reproduction steps.
Please avoid opening a public issue for undisclosed vulnerabilities.

## Design Guarantees
- **No telemetry** and **no window content reading** (bounds/layer/PID only).
- **No Screen Recording or Accessibility permissions** requested on macOS.
- **Data-only community packs** (TOML + PNG, strict size/dimension/sprite caps,
  unknown keys rejected, no scripting).
- **Relay safety**: short-lived invite codes, mutual acceptance, block list,
  per-connection rate limiting, 2 KB message cap, and 200-char text cap.
- Official releases are published exclusively on GitHub:
  https://github.com/jojin1709/frostfall/releases
