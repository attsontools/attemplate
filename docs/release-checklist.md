# Template production verification

The user authorized the production repository, Publisher setup, release tags, Catalog publication and Host retirement. No additional per-operation approval is pending. Real historical data is outside this verification.

## Repository and trust

- Public repository: https://github.com/attsontools/attemplate, default branch `main`.
- Publisher: `attson-template-2026-01`, delegated by signed AT Tool Root sequence 15.
- The Publisher private key has an offline backup. The three Publisher secrets are configured in the production environment without logging their contents.
- Catalog identity: `com.attson.template`, immutable release prefix `AT.Template`, permissions `host.theme.read` and `host.template.project`.
- SDK revision remains `c037669a13b98c5d63c6f19c8ee846a63e40c688`.

## Release acceptance

Accepted baseline is `v0.1.0-alpha.7` (Actions run `46915842707`); accepted candidate is `v0.1.0-alpha.8` (run `46915842546`, attempt 2). Both tags identify source `2b6aaa4`. Both five-target releases succeeded with exactly ten nonempty assets. The candidate macOS arm64 job initially could not acquire a hosted runner; retrying that job succeeded while preserving the four completed builds and the original tag.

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
- Alpha.5/alpha.6 passed frontend tests/build, plugin build, service/desktop Rust tests and all five native builds. Alpha.7/alpha.8 add the image-variant field fix and a method-specific standalone PSD budget. Both versions passed their complete release checks.

`tests/standalone_data.rs` checks shared fresh app-directory resolution on all supported platform families. `tests/data_owner.rs` checks fresh project persistence, exclusive owner rejection/release and unchanged controlled legacy sentinels. Supervisor/transport tests check competing launches, stale endpoints and authenticated requests. Fixtures use temporary generated files; no real historical data is read or migrated.

## Executed production acceptance

- Both baseline and candidate releases contain exactly five installers and five signed `.atpkg` packages.
- Official Catalog PR138/139 were merged as sequences 39/40. Root remains sequence 15, all twelve other applications are unchanged, and all five artifacts match each immutable Release URL, size and SHA-256.
- Host verification of the downloaded macOS arm64 packages passed release digest/size, delegated Publisher signatures and all payload hashes.
- The official alpha.7 functional test passed generated PSD import, project editing/save/load/rename/delete, asset import/save/list/delete, source registration, two rendered image variants and selected export. The selected export is 101x55 and its center pixel is blue. A second client and a service restart see the persisted project/assets. Public results do not expose fixture paths.
- The exact signed-Catalog alpha.8 candidate passed install/start/disable/re-enable/upgrade, deliberate installed-executable corruption rejection, rollback, retry, launch confirmation, uninstall retaining data and reinstall. Project/settings and asset dimensions/pixels remain correct across transitions. Controlled legacy sentinels remain unchanged; no takeover marker is created.

The standalone functional source tests and all-five-target native PSD import smoke supplement these packaged Host tests; they do not replace GUI acceptance.

## Released Host integration

Pure-shell Host integration is released in [AT Tool v0.8.64](https://github.com/attsontools/attool/releases/tag/v0.8.64). All five build targets and the publish job passed. The twelve release assets, updater signature, ten downloaded file hashes and all five updater archive inventories were verified against the installed updater trust key; each Host embeds the production Catalog root and trusted updater key. Host verification is tracked in `attsontools/attool/docs/testing/platform-shell-closeout.md`. Interactive browser acceptance is unavailable while the browser remains unpaired; the protocol and package tests do not claim GUI acceptance or platform device testing. No real historical user data was inspected or migrated.
