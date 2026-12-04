# Agent #3 — independently consumable migration pieces

This is a handoff, **not a request to merge draft PR #26**. Symul can proceed without that PR. Take only a needed piece; none requires the other pieces or the aggregate desktop changes. Unverified parity rows remain In progress.

## Provenance and limits

- Source snapshot: `d4a618c1106aa97cef342aaa2a63a66d5b2c0ba6` on `arena/6507127e-scbrowser-in-rust`.
- Patch application baseline: main `799b9c2afe7fa1a87e1b9e36a218c285ed0c21a5` (not a promise of clean application to a different migration target).
- Each patch independently passed `git apply --cached --check` against that baseline using a temporary index. Pieces 02/03 also passed reverse-application checks against the source snapshot. No branch was switched or created.
- Patch contents are implementation changes written in this work, extracted without the other owners' native UI work or original TypeScript sources. Existing repository interfaces and third-party crates are dependencies, not newly authored components.
- CI evidence below is from the **aggregate source snapshot**, not a claim that these extracted patches have independently compiled or passed tests on Symul's target. The extraction's verified property is clean application to the named baseline. Re-run the listed tests after adaptation.
- Do not cherry-pick the mixed feature/integration commits or the main merge as a migration shortcut.

## 01 — CEF test-runtime discovery (workflow only)

**File:** `01-cef-test-runtime.patch` — one workflow, 22 patch lines.

Build desktop tests without executing them, discover the extracted `libcef.so`, export its directory in `LD_LIBRARY_PATH`, then execute the tests. Persist the variable for subsequent job steps. Discovery follows compilation so an empty runtime cache is supported.

- Dependencies: Linux runner, Bash, `find`, the existing CEF crate/runtime extraction, `CEF_PATH`, and GitHub Actions' `GITHUB_ENV`.
- **No feature, profile-format, UI, or application-runtime changes.** Not needed by portable-only builds.
- Provenance: runtime-path behavior from the workflow-only commit `d4a618c`. The supplied patch adapts it to main's simpler workflow and intentionally excludes this branch's logging/annotation changes. The adapted patch itself has not run in CI.
- Evidence: at source `d4a618c`, lint and non-desktop tests passed; the `Run desktop-enabled tests` step passed and proceeded to native Xvfb smoke. This establishes that the executable which previously failed to load `libcef.so` now ran successfully. It does not establish feature parity or a passing smoke suite.
- Target check: run the desktop-enabled suite, including the CEF-facing binary unit tests, with both cold and warm CEF caches. Cold-cache behavior is designed for but not separately verified by this run.

## 02 — UTF-16/BOM filename policy (portable)

**File:** `02-save-filenames.patch` — two files, 102 patch lines.

Bound saved-page titles to 120 UTF-16 units without emitting partial Unicode characters, and treat JavaScript's BOM as whitespace. Include the standalone filename/extension regression file.

- Dependencies: existing `page_tools::save` module/public helpers, `url`, and the existing `scterra` library test interface. No CEF, desktop wiring, or new crates.
- Files: `src/page_tools/save.rs`, `tests/save_page.rs`.
- Provenance: the filename fix in `e07a610`, plus the complete authored portable test file needed on the named main baseline. Its unrelated workflow edit is **excluded**.
- Evidence: all three `tests/save_page.rs` tests are in the passing `d4a618c` non-desktop suite; that suite also passed at `1e5c7fc`. This does not verify chooser or saved-page contents.
- Target check: `cargo test --locked --no-default-features --test save_page`.

## 03 — Complete-HTML bundle writer (portable core only)

**File:** `03-complete-html-core.patch` — seven files including module registration/Cargo metadata; 968 patch lines.

Convert an already captured Chromium MHTML snapshot into a rendered HTML file and a sibling resources directory. Bound MIME size/part count/decoded size/nesting; decode base64 and quoted-printable; use generated resource filenames; rewrite HTML, CSS imports/URLs/image-set, frames, base URLs and srcset; stage resources and atomically replace the root. Remove stale integrity/crossorigin only on captured CSS whose bytes are rewritten; retain checks on remote CSS.

- API: `page_tools::complete_save::write_complete(path: &Path, snapshot: &str) -> io::Result<PathBuf>`. The result is the resource directory path. Failure leaves existing HTML untouched and removes staging files. Successful replacement deliberately does not delete older resource directories.
- Dependencies: `html5ever = 0.26`, `markup5ever_rcdom = 0.2`, `cssparser = 0.38`; existing `url`, `base64`, `percent-encoding`, `tempfile` and standard I/O. Included Cargo metadata/lock changes are specific to this Rust target. For another target, declare equivalents and regenerate its lockfile rather than copying this one indiscriminately.
- Files: `src/page_tools/complete_save.rs`, its `css.rs` and `mime.rs` children, `tests/complete_save.rs`, `Cargo.toml`, `Cargo.lock`, and the single `pub mod complete_save` registration. **No find-module registration, CEF snapshot adapter, chooser, shortcuts, native chrome, or aggregate desktop changes.**
- Provenance: authored core from `76129e1`, corrected to cssparser 0.38, including subsequent resource-safety and integrity fixes through `b2f9ba6`. Do not cherry-pick those mixed commits wholesale; use this extracted core.
- Evidence: all seven `tests/complete_save.rs` cases are in the passing `d4a618c` non-desktop suite. Six cases passed at `1e5c7fc` before the final captured-CSS integrity/resource-type test was added. Native capture/open behavior is separate and must not be inferred from these portable results.
- Target checks: `cargo test --locked --no-default-features --test complete_save`; `cargo clippy --locked --all-targets -- -D warnings` with the target's desktop dependencies where applicable.
- Not parity-complete: rejects legacy text encodings; uncommon resource-reference forms and completeness of the caller's captured snapshot need review. This core performs no network fetching and does not itself capture a browser page. Do not promote `savePage.ts` solely on these tests.

### Seven portable bundle scenarios

1. HTML/CSS imports, inline styles, srcset/data URLs, frame/CID and base-URL rewriting, including escaped CSS URLs/image-set.
2. Quoted-printable Unicode and soft line breaks.
3. Malformed snapshots preserve existing HTML and leave no resource directories.
4. Resource locations/CIDs cannot become filesystem paths; replacement cannot overwrite user files in older asset directories.
5. Excessive document nesting/part count and duplicate CIDs fail safely.
6. Failed root replacement cleans staged resources and retains an existing destination directory.
7. Rewritten captured CSS loses stale integrity while remote integrity/crossorigin remain; captured JavaScript receives a usable local extension.

## Source CI receipts (exact head only)

All three runs below have head `d4a618c1106aa97cef342aaa2a63a66d5b2c0ba6`:

| Check | Receipt | State at preparation |
|---|---|---|
| Lint | https://github.com/Chibbit-99/scBrowser-in-rust/actions/runs/47283852096/job/144875651338 | Passed |
| Non-desktop tests | https://github.com/Chibbit-99/scBrowser-in-rust/actions/runs/47283852039/job/144875650739 | Passed |
| Desktop-enabled tests + Xvfb smoke | https://github.com/Chibbit-99/scBrowser-in-rust/actions/runs/47283852037/job/144875651314 | Desktop-enabled step passed; smoke **20 passed / 2 failed** |

The completed smoke result, partial failure boundaries and exact 22-scenario inventory are recorded in [`desktop-d4a618c.md`](desktop-d4a618c.md). No result from main or another branch is evidence for these pieces.

## Deliberately withheld from an independent-ready handoff

The notification renderer/readiness bridge, complete-save native adapter, bookmark-result chrome, watch-picker wiring, session/history restoration, cookie observation, and mixed settings/native-layout integration are not bundled here. They require their own dependencies, review and native evidence. Their existence in draft #26 must not block migration or imply that their parity rows are Done.
