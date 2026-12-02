# scTerra

## Rust rewrite

The Rust desktop browser is in progress on `main`. The Electron implementation at [the original snapshot](https://github.com/Chibbit-99/scBrowser-in-rust/tree/original) is the reference for appearance, behavior and platform support. Follow the [file-by-file checklist](RUST_REWRITE.md) for the source, Rust destination and verification of each port.

The current Rust build runs on Linux using Chromium Embedded Framework (CEF). It covers core browsing, tabs and split view, a persistent profile, private windows, history, bookmarks, downloads and several internal pages. The full interface and feature set are still being ported. Automatic builds of `main` are paused until the Rust rewrite reaches parity.

Use stable Rust and a Linux desktop with the Chromium runtime libraries, including GTK 3, NSS, GBM and ALSA. Cargo downloads the matching CEF runtime on the first desktop build. See the CEF Rust bindings for details on a shared `CEF_PATH` installation. [cef-rs build instructions](https://github.com/tauri-apps/cef-rs#usage)

```sh
cargo build --locked
cargo run --locked
cargo test --locked
cargo test --locked --no-default-features
```

For Chromium's namespace sandbox on a system with unprivileged user namespaces enabled, launch with `cargo run --locked -- --disable-setuid-sandbox`. A regular launch can also use a configured Chromium setuid sandbox helper. The Rust browser uses a separate profile directory from the Electron app. Set `SCTERRA_DATA_DIR` to select a specific Rust profile.

The Linux desktop smoke test requires Xvfb and xdotool. It starts a loopback fixture server and uses a throwaway profile.

```sh
xvfb-run -a cargo test --locked --test desktop_smoke -- --ignored
```

## Electron reference build

A modern, AI-native browser for Linux, Windows and macOS, inspired by Firefox and Dia.
Built on Electron. See [Plan.md](Plan.md) for the product and technical roadmap.

## Getting started

Requires Node 22+ and pnpm 10 (`npm i -g pnpm`, or prefix commands with `npx pnpm@10`).

```bash
pnpm install
pnpm dev          # run with hot reload
pnpm typecheck
pnpm test
pnpm e2e          # drive the built app with Playwright
pnpm dist         # build installers into apps/desktop/release
```

## Layout

| Path | What lives there |
|---|---|
| `apps/desktop/src/main` | Main process: window, `TabManager`, keyboard shortcuts, IPC, `sc://` internal pages |
| `apps/desktop/src/preload` | The only bridge between the chrome UI and the main process (`window.scb`) |
| `apps/desktop/src/renderer` | Browser UI (React): chrome, the overlay above pages, and the `sc://` pages |
| `server` | Deno service behind scTerra AI, with rate limits; see [server/README.md](server/README.md) |
| `packages/ai` | AI providers, streaming and prompt context; pure TypeScript with no Electron |
| `packages/shared` | Typed IPC contract, tab types, omnibox URL/search resolution |
| `packages/ui` | Design system: tokens, Tailwind theme, base components |

## Design rules

- Colours, type, spacing, radii, shadows and motion come from `packages/ui/src/tokens.css`.
  The Tailwind theme (`theme.css`) removes all Tailwind defaults, so only token-based utilities exist.
- One icon set (Lucide, 1.5–1.75 stroke), one accent colour, three elevation levels.
- Web pages run sandboxed. A preload exists in every tab but exposes nothing except on `sc://` pages, which websites can't open or frame, and the main process re-checks the calling frame. The chrome UI only talks to the main process
  through the channels declared in `packages/shared/src/ipc.ts`, and every argument is validated.

## Keyboard shortcuts

Most of these can be changed in Settings, under Keyboard shortcuts.

| Shortcut | Action |
|---|---|
| Ctrl T / Ctrl Shift T | New tab / reopen closed tab |
| Ctrl W | Close tab |
| Ctrl L, Alt D, F6 | Focus the address bar |
| Ctrl R, F5 (Shift for hard reload) | Reload |
| Alt ← / Alt → | Back / forward |
| Alt Home | Home page |
| Ctrl Tab, Ctrl PgUp/PgDn, Ctrl 1–9 | Switch tabs |
| F12, Ctrl Shift I | Developer tools for the page |
| Ctrl F | Find in page |
| Ctrl D / Ctrl Shift D / Ctrl Shift B | Bookmark page / bookmark all tabs / show bookmarks bar |
| Ctrl H, Ctrl J, Ctrl Shift O | History, downloads, bookmarks |
| Ctrl S | Save page |
| Ctrl Shift Delete | Clear browsing data |
| Ctrl , | Settings |
| Ctrl Shift L | Fill a saved password |
| Ctrl = / Ctrl - / Ctrl 0 | Zoom in / out / reset |
| Ctrl Shift A | Assistant |
| Ctrl K | Command palette |
| Ctrl . | Link hints: type the letters on a link or button to click it |
| Ctrl or Shift click on tabs | Pick several tabs, then right-click to act on them together |
| Ctrl Shift E | Search tabs, and the words inside them |
| Tab after a keyword (`yt`, `wiki`, `gh`) | Search that site from the address bar |
| Ctrl Alt 1–9 | Switch workspace |
| Ctrl Shift S | Screenshot |
| F9 | Reader view |
| Ctrl P | Print |
| F11 | Full screen |
| Ctrl Q | Quit |

## Copyright

Copyright © 2026 sc-simpledev. All Rights Reserved. See [LICENSE](LICENSE).

Installers include the [Xray core](https://github.com/XTLS/Xray-core), which is under the Mozilla Public License 2.0, with its own license file beside it. Other bundled libraries keep their own licenses.

## Important
Only work on your own branch; do not merge branches without both approval of Alex and Nathan.
Alex will work on `main`
