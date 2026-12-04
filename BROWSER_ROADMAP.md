# Rust browser feature roadmap

Build a distinct Rust/CEF browser. Use scBrowser as a reference for what a feature does, not as the source for new code, copy, styles, or artwork. Keep [RUST_REWRITE.md](RUST_REWRITE.md) as the historical source inventory and claim ledger. This roadmap tracks the browser users can actually run.

## Work in parallel

Choose a behavior and its acceptance check, name its owner, and list the files or sections before editing. Keep work on small, independently reviewable branches. If a PR mixes independent work with material that needs permission, split the independent work so it can be reviewed while the other part is held. Do not transfer someone else's work or mark its rows Done in the inventory.

Coordinate changes to shared code such as `src/desktop/mod.rs`, `src/desktop/client.rs`, `src/desktop/pages.rs`, `src/profile.rs`, and `tests/desktop_smoke.rs`. Name the exact functions or sections, agree on merge order, and rerun checks on the resulting commit. A clean Git merge is not proof that two patches preserve each other's behavior.

## Feature acceptance checklist

A unit-tested helper is progress, not proof of a working feature. Mark an item complete when the stated behavior has been exercised, link the exact commit and test, and say which platforms were actually tested. Record intentional design differences instead of copying expression to make tests pass.

| Area | Next verifiable behavior | Current boundary |
| --- | --- | --- |
| Reader | Change font, size, width, or theme, then reopen Reader and restart; the chosen profile keeps the settings. | [Ubuntu CEF verification](https://github.com/Chibbit-99/scBrowser-in-rust/pull/32) confirmed F9 extraction and return, not style persistence. |
| History | With only disposable visits, confirm that an initial keyboard activation, blur, timeout and held-key repeat cannot clear history; two separate deliberate activations can. | The current route renders the confirmation button. Native keyboard behavior is still to be measured. |
| Tab and sidebar UI | Exercise keyboard focus, selected tab switching and sidebar controls in the running browser; verify state survives only where intended. | Keep shared desktop wiring separate from original styling and graphics; coordinate the current overlapping work before landing it. |
| Experimental appearances | Add distinct visual effects with an off state and reduced-motion behavior; verify they don't interfere with basic navigation. | Do not integrate copied effect styles. Use independently made CSS and visual assets. |
| Web Search / assistant | Complete an explicit search action, show its result or failure, and verify the existing privacy and cancellation boundaries using synthetic fixtures. | Implement in owned modules first; coordinate the small registration patch separately. |
| Local privacy and content tools | Verify profile-separated stats capture and explicitly opened, bounded navigation/display tools in a running browser. | [Privacy storage](https://github.com/Chibbit-99/scBrowser-in-rust/pull/31) and [JSON / link target helpers](https://github.com/Chibbit-99/scBrowser-in-rust/pull/29) do not establish native capture, clipboard, or overlay wiring. |
| Local file previews | Keep opened content isolated and verify access boundaries, safe display, and expired or missing content. | [Ubuntu tests](https://github.com/Chibbit-99/scBrowser-in-rust/pull/32) confirmed ordinary local-file opening and top-level preview URL rejection. Active document or script previews are not covered by this milestone. |

## Before distributing builds

Use distinct branding and visuals. For each shipped item, record independently authored provenance or the license/permission that covers it; have any retained original code or assets specifically covered before distributing them. Do not treat existing history or a GitHub fork as evidence of that permission. Audit inherited icon, tokens, and styles, including generated output. Preserve third-party notices and verify them by inspecting the actual locally staged archive or installed application; a source license file or a green CI build is not package evidence.

Keep Windows and Linux evidence separate. Current standard desktop smoke runs on Ubuntu CEF; do not label a feature tested on Windows or declare an installer verified until the corresponding test and package checks have actually run. No release is authorized by this document.
