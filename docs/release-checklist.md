# Template Release Gate

This checklist records the remote and production work required before the AT Tool Template retirement commits may enter `main`. It does not authorize or perform any remote operation.

## Hard Gate

- [ ] Keep AT Tool branch `refactor/remove-all-builtins` isolated from `main` until every item below passes.
- [ ] Record the baseline and candidate SemVer values used for upgrade and rollback testing.
- [ ] Preserve the offline Publisher private key outside both repositories and CI logs.

## Local Evidence

- [x] `pnpm test`: 7 files, 33 tests passed.
- [x] `pnpm build`: TypeScript and standalone Vite build passed.
- [x] `pnpm package:plugin:test`: plugin build, test signing, package verification, and local macOS aarch64 package generation passed.
- [x] `SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk cargo test`: 35 tests passed.
- [x] AT Tool `pnpm test`: 34 files, 243 tests passed.
- [x] AT Tool `pnpm test:catalog`: 60 tests passed.
- [x] AT Tool `pnpm build`: TypeScript and Vite build passed.
- [x] AT Tool Rust tests: 232 passed, 3 external-package tests ignored, 0 failed.

These results are local evidence from 2026-11-30. They do not satisfy the production gate by themselves.

## Repository And Publisher Setup

- [ ] Create the public repository `attsontools/attemplate` with `main` as its protected release branch.
- [ ] Push the reviewed local commit history only after explicit remote authorization.
- [ ] Confirm GitHub Actions has runners for all five targets:
  - `aarch64-apple-darwin`
  - `x86_64-apple-darwin`
  - `aarch64-unknown-linux-gnu`
  - `x86_64-unknown-linux-gnu`
  - `x86_64-pc-windows-msvc`
- [ ] Create the `prod` environment and provision `ATTEMPLATE_PUBLISHER_KEY_ID`, `ATTEMPLATE_PUBLISHER_PRIVATE_KEY`, and `ATTEMPLATE_PUBLISHER_PUBLIC_KEY`.
- [ ] Set `ATTEMPLATE_PUBLISHER_KEY_ID` to `attson-template-2026-01` and verify the configured public key is derived from the private key.
- [ ] Authorize `attson-template-2026-01` through the AT Tool offline Root Publisher ceremony without rotating or exposing the Root private key.
- [ ] Confirm the AT Tool Catalog registry still maps `com.attson.template` to `attsontools/attemplate`, `AT.Template`, and permissions `host.theme.read` plus `host.template.project`.

## Release Assets

- [ ] Push reviewed baseline and candidate tags using `v`-prefixed SemVer only after explicit tag authorization.
- [ ] Confirm the release workflow passes its test job and all five native build jobs.
- [ ] For each version, verify the GitHub Release contains exactly these ten non-empty assets and no extras:
  - `AT.Template_<version>_linux_aarch64.atpkg`
  - `AT.Template_<version>_linux_aarch64.deb`
  - `AT.Template_<version>_linux_x86_64.atpkg`
  - `AT.Template_<version>_linux_x86_64.deb`
  - `AT.Template_<version>_macos_aarch64.atpkg`
  - `AT.Template_<version>_macos_aarch64.dmg`
  - `AT.Template_<version>_macos_x86_64.atpkg`
  - `AT.Template_<version>_macos_x86_64.dmg`
  - `AT.Template_<version>_windows_x86_64.atpkg`
  - `AT.Template_<version>_windows_x86_64.exe`
- [ ] Run `node scripts/verify-release.mjs assets <download-directory> <version>` against downloaded assets.
- [ ] Verify every `.atpkg` contains the target service, target PSD bridge, `LICENSE`, `THIRD_PARTY_NOTICES.md`, all three third-party license files, `manifest.json`, and `manifest.sig`.
- [ ] Verify `manifest.sig` with the authorized Publisher public key and verify every payload SHA-256 declared by `manifest.files`.
- [ ] Confirm the manifest identity, version, target, Host API range, permissions, service protocol, and native entry match the release target.

The current workflow does not publish top-level `SHA256SUMS` or detached checksum assets. Package signatures and per-file SHA-256 values are inside each signed `.atpkg`; do not claim additional checksum assets unless the workflow is deliberately changed and tested.

## Catalog Publication

- [ ] Publish the baseline version through the AT Tool Catalog workflow using the immutable GitHub Release tag and asset URLs.
- [ ] Confirm Catalog inspection accepts all five `.atpkg` files, the authorized Publisher key, exact file layout, hashes, permissions, service, PSD bridge, and licenses.
- [ ] Confirm the signed production Catalog is discoverable by a clean AT Tool installation.
- [ ] Publish the candidate version through the same workflow and confirm the Catalog exposes it as an upgrade without mutating the baseline release.

## AT Tool Lifecycle

- [ ] Install the baseline from the production Catalog on a clean AT Tool profile for every supported OS/architecture available to release testing.
- [ ] Launch Template without restarting AT Tool and verify the dynamic tool ID is `plugin:com.attson.template`.
- [ ] Import a real PSD, edit and save a project, import an asset, register batch sources, render outputs, and save selected outputs.
- [ ] Confirm public responses expose only opaque IDs and bounded previews, with no local source, asset, output, or data-directory paths.
- [ ] Upgrade from the baseline to the candidate version and verify projects, assets, settings, and the Native Service connection remain usable.
- [ ] Exercise rollback to the previous installed generation and verify the previous package and retained data still work.
- [ ] Disable and re-enable the application; confirm the entry and service lifecycle follow state without restoring a built-in Template.
- [ ] Uninstall and reinstall the application; confirm data is preserved by default and the reinstalled service reuses it.

## Fresh Application Data

- [ ] Use a fresh isolated `${app_data_dir}/native-services/com.attson.template` directory; verify standalone and plugin resolve the same directory.
- [ ] Verify the legacy `${app_data_dir}/ecommerce` fixture remains untouched and no takeover marker or backup is created.
- [ ] Verify new projects persist across service restarts without a takeover capability, marker, or migration.
- [ ] Verify a second process cannot claim the store while its exclusive lease is held, and can reopen it after the first process closes.
- [ ] Verify a second service owner is rejected while the first lease is alive.
- [ ] After ownership is established, disable, uninstall, reinstall, and temporarily break the service; confirm AT Tool never reopens the Template database or restores hidden commands.

## Host Retirement Approval

- [ ] Re-run the independent application and AT Tool verification matrices against the exact release commits.
- [ ] Confirm the AT Tool package contains no Template UI, commands, SQLite owner, renderer, PSD bridge, or Template build/update artifact.
- [ ] Archive lifecycle evidence, release URLs, Catalog version, Publisher key ID, fresh data path, exclusive lease results, and tested platform matrix.
- [x] User authorized production publication and Host retirement in this session; proceed after verification.

Only after every unchecked item above is complete may Template be described as production-complete.
