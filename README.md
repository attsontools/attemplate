# AT Template

AT Template is the standalone and Catalog-delivered main-image template editor for AT Tool. The same Vue application runs in a Tauri desktop shell or through Host API 2.x as `com.attson.template`.

## Development

```bash
pnpm install
pnpm test
pnpm build
SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk cargo test
```

The native service uses a fresh application directory at `com.attson.attool/native-services/com.attson.template` under the platform data root, shared by standalone and plugin modes. Historical AT Tool `ecommerce` data is never opened or migrated. The PSD bridge is resolved only beside `attemplate-service` and is bundled in both standalone installers and signed `.atpkg` packages.

## Release

Tags matching `vX.Y.Z` build macOS arm64/x64, Linux arm64/x64, and Windows x64 installers plus one signed Catalog package per target. Release publication requires the `prod` environment and all three `ATTEMPLATE_PUBLISHER_*` secrets. Production publication remains gated on the manual checklist in `docs/release-checklist.md`.
