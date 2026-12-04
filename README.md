# scTerra

## Rust rewrite

The Rust desktop browser is in progress on `main`. The Electron implementation at [the original snapshot](https://github.com/Chibbit-99/scBrowser-in-rust/tree/original) is the reference for appearance, behavior and platform support. Follow the [file-by-file checklist](RUST_REWRITE.md) for the source, Rust destination and verification of each port.

The current Rust desktop build runs on Linux using Chromium Embedded Framework (CEF). It covers core browsing, tabs and split view, a persistent profile, private windows, history, bookmarks, downloads and several internal pages. The full interface and feature set are still being ported. GitHub Actions runs Rust quality checks and Linux desktop tests, plus shared non-desktop tests on Linux and Windows. The Windows desktop browser, its smoke tests, and automated release builds remain pending.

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

## Hosted AI service (experimental)

The Rust service is a separate binary. Configure at least `API_KEY_1` and `MODEL_1` in your environment, then run:

```sh
cargo run --locked --no-default-features --bin scterra-hosted-ai
```

It listens on all interfaces on port 8787 by default (`PORT` changes the port) and exposes `/health`, `/v1/models`, and `/v1/chat/completions`. Treat the provider key as a secret; do not commit it. The listener does not authenticate clients, and its rate and token limits are in-memory and per process. Do not expose it publicly without appropriate access controls, TLS, and shared limits. Deno KV and Cloudflare Worker deployment have not yet been ported; the service rejects `USE_KV=true` rather than silently using per-process counters.
