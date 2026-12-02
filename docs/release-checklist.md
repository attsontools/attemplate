# Template production verification

The user authorized the production repository, Publisher setup, release tags, Catalog publication and Host retirement. No additional per-operation approval is pending. Real historical data is outside this verification.

## Repository and trust

- Public repository: https://github.com/attsontools/attemplate, default branch `main`.
- Publisher: `attson-template-2026-01`, delegated by signed AT Tool Root sequence 15.
- The Publisher private key has an offline backup. The three Publisher secrets are configured in the production environment without logging their contents.
- Catalog identity: `com.attson.template`, immutable release prefix `AT.Template`, permissions `host.theme.read` and `host.template.project`.
- SDK revision remains `c037669a13b98c5d63c6f19c8ee846a63e40c688`.

## Release acceptance

Intended baseline is `v0.1.0-alpha.7` (Actions run `46915842707`); intended candidate is `v0.1.0-alpha.8` (run `46915842546`). Both tags identify source `2b6aaa4`. Their five-target release workflows are running; these versions are not yet accepted production replacements.

Earlier alpha.1/alpha.2 packages built successfully but failed real packaged PSD import. They remain off Catalog. Alpha.3/alpha.4 failed the stronger native PSD smoke and are preserved. Alpha.5/alpha.6 passed all five builds but actual production acceptance exposed an image-variant DTO mismatch: the editor sends `sourceId`, while the service enum expected `source_id`. A generated-image regression now validates the actual rendered pixels and passed after correcting the variant field mapping. Baseline Catalog PR137 was closed unmerged. Failed or rejected versions are never reused.

The initial defect compared an integer enum through its string representation, which changed with Python versions. The parser now compares `ColorMode.RGB` directly. Production PSD bridge timing on macOS was 33.56 seconds cold and 22.66 seconds on the next run. Host previously used a 30-second default; its PSD budget is now 110 seconds, within the plugin SDK's 120-second deadline. The standalone client uses the same PSD budget. Both budget regressions failed before the fix and passed afterward.

Each native builder generates a 101x55 RGB/8 PSD with an image layer, imports it through the actual PyInstaller executable and checks the project, preview and assets. This exposed a missing Linux SciPy compatibility module; the builder now collects that specific namespace.

Every accepted release must contain exactly five installers and five signed `.atpkg` packages, covering macOS arm64/x64, Linux arm64/x64 and Windows x64. The release workflow checks the exact asset set. Catalog publication verifies all five package signatures, payload hashes, target, permissions, service identity, PSD bridge and license payloads. There are no top-level checksum assets for this application; package signatures and payload SHA-256 values are inside each `.atpkg`.

## Executed source verification

At the release source on 2026-12-02:

- Frontend: 33 tests passed.
- Rust: 30 tests passed, including the image-batch and PSD-budget regressions.
- Python bridge: 4 regression tests passed.
- Rust formatting passed.
- Alpha.5/alpha.6 passed frontend tests/build, plugin build, service/desktop Rust tests and all five native builds. Alpha.7/alpha.8 add the image-variant field fix and a method-specific standalone PSD budget. Their complete release checks are running.

`tests/standalone_data.rs` checks shared fresh app-directory resolution on all supported platform families. `tests/data_owner.rs` checks fresh project persistence, exclusive owner rejection/release and unchanged controlled legacy sentinels. Supervisor/transport tests check competing launches, stale endpoints and authenticated requests. Fixtures use temporary generated files; no real historical data is read or migrated.

## Pending production gates

- Successful baseline and candidate five-target releases with exactly ten nonempty assets each.
- Baseline and candidate publication through the signed official Catalog, preserving all existing applications.
- Host production package tests for actual PSD import, project editing/persistence, explicit asset import/save/list/delete, source registration, batch rendering and selected export with pixel validation.
- Exact signed-Catalog candidate matching plus install/start/disable/re-enable/upgrade/failed-launch rollback/retry/uninstall/reinstall with retained fresh data.
- Final pure-shell Host integration and signed five-platform Host release.

Host verification is tracked in `attsontools/attool/docs/testing/platform-shell-closeout.md`. Interactive browser acceptance is unavailable while the browser remains unpaired; the protocol and package tests do not claim GUI acceptance or platform device testing.
