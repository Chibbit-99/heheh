# Migration roadmap: a standalone Rust browser

**Decision:** Build the product in a new, non-fork repository with distinct branding and a fresh Git history. Keep Rust and CEF. Use scBrowser as a reference for observable behavior, not a source of implementation, styling, branding, or test fixtures. The existing repository stays in place: no history rewrite, branch deletion, or automatic transfer.

**Today’s boundary:** The current work continues in the old repository where it is independent and scoped. There is no destination yet and no code has moved. The [feature roadmap](BROWSER_ROADMAP.md) describes what users should be able to do; [RUST_REWRITE.md](RUST_REWRITE.md) remains the old claim and evidence ledger.

## 1. Prepare in parallel, without freezing feature work

- [ ] **Owner:** Create an empty, private, non-fork repository and provide its URL and access. Private is useful for staging; it is not a substitute for permission.
- [ ] **Integration lead:** Pin the source commit and inventory the first build's dependency closure, including Rust modules, generated files, embedded resources, workflows, toolchain pins, and CEF runtime. Classify each candidate as **verified for transfer**, **replace independently**, or **hold**. Record source path and commit, provenance/licence or permission basis, dependencies, and destination. Do not bulk copy the tree.
- [ ] **Feature owners:** Continue on disjoint independent work. For mixed changes such as #22, split independently authored behavior from copied or uncertain material; no one needs to wait idle for the whole PR. Coordinate shared files before edits. The old ledger stays authoritative for its existing claims until cutover.

### What moves and what stays

| Prepare for the new repo | Leave behind or replace |
| --- | --- |
| Approved, provenance-checked Rust code with its tests; a dependency/lockfile set reviewed against the files actually used; independently written synthetic fixtures. | The original TypeScript tree and branch, old Git history, unreviewed code, copied tests and assets, real browser profiles, cached data, credentials, secret configuration, and build artifacts. |
| Fresh neutral branding and profile namespace. New icon, text, and styles, or separately sourced assets with documented terms. | The inherited app icon, design tokens, copied or closely adapted styles including embedded effects, and compiled CSS derived from them. A license for the CSS build tool does not clear the input styles. |
| Full notices for the actual shipped dependencies and resources. Preserve attribution where required. | Any item whose license, ownership, or permission is unclear. Written permission can clear only the uses and material it covers. Do not assume GitHub fork access or a fresh repository clears prior copies. |

## 2. Land the smallest genuinely buildable baseline

1. **Start with a fresh neutral crate and CI.** Build a minimal core and an opt-in CEF desktop entry point. Keep manifest and test configuration scoped to the files that actually move. Do not assume turning off the desktop feature in the old crate produces an asset-free baseline; its shared UI also embeds resources.
2. **Close the resource dependency chain.** Use only reviewed code and independently authored neutral UI; omit nonessential internal pages, generated icon tables, and embedded fonts until sourced and cleared. Replace inherited icon and tokens before embedding them. Regenerate any compiled CSS from the new inputs rather than copying the old output. Do not weaken the CEF sandbox to get the first launch working.
   - The old crate’s unconditional `internal_pages` and `web_ui` pull in generated CSS, JavaScript, icon definitions, and fonts even with desktop disabled. The desktop shell additionally embeds the old icon, tokens, other page styles and font subsets. Start without that module tree, internal pages, or the experimental hosted-AI binary. Use OS window controls, a system font, and a distinct disposable profile path for the first launch.
   - Keep the reviewed **third-party CEF runtime** separate from product art. Match the tested CEF bindings/runtime, subprocess dispatch, resources and locales, and verify the sandboxed process lifecycle. The old project’s runnable desktop entry is Linux-only; Windows requires its own bootstrap and launch test, not just a cross-compile.
3. **Prove the baseline in the new repo.** Require locked builds, formatting check, strict Clippy, non-desktop tests, desktop tests, and an Ubuntu CEF/Xvfb smoke on a disposable profile. The app should launch, navigate to a local fixture, and open/switch/close a tab without relying on the old repo or profile. Keep these as non-publishing checks. A Windows desktop test is a separate gate; a Linux run is not Windows proof.

## 3. Transfer claims by feature, in small batches

- [ ] Create one active feature ledger in the new repo. Each claim records **owner, observable behavior, exact files or shared sections, acceptance test/platform, blockers, and old ledger/PR link**.
- [ ] Pull in reviewed batches with a clear build and test boundary: window and tabs first; address bar and safe navigation; profile-backed history, bookmarks and settings; then sidebar, Reader and other tools. More complex work can proceed independently while integration stays scoped. Leave excluded or unverified features open; don't carry over a Done label without evidence.
- [ ] Change the authoritative claim location only when that feature moves. Link old work rather than duplicating ownership. Ask each active worker to confirm the transfer and their next branch. Only integrators coordinate queue order; no speculative rewriting of shared files.

## 4. Cut over only when it works

- [ ] New repo builds cleanly from a fresh checkout and exact-main checks pass. Default use does not need an old profile, old repository checkout, or proprietary asset.
- [ ] The feature ledger maps all active claims and unresolved PRs. Each is explicitly **moved**, **still running in the old repo**, or **held with a reason**.
- [ ] Record the cutover commit and tell all agents where to push and which checklist is authoritative. Keep the old repository available as a historical reference while rights and access are resolved; no destructive or visibility changes are part of this plan.
- [ ] If the candidate fails, keep the agents on their current scoped work, fix the new baseline, and retry. Prefer a short integration freeze at handoff, not a freeze while the new repo is being prepared.

## 5. Distribution is a separate approval gate

Confirm provenance for the exact release candidate and inspect the actual staged package for all applicable notices, including any shipped CEF/Chromium runtime, Lucide/Feather, Tailwind, Geist fonts and other bundled dependencies. Verify Windows and Linux installers separately if offered. Do not publish a release or transfer existing user profiles as part of migration. Get explicit approval before any release, signing, publishing, or destructive cleanup.
