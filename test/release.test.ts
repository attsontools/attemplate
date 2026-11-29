// @ts-nocheck
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

import {
  assertPluginReleaseManifest,
  assertVersionAlignment,
  expectedReleaseAssets,
  requiredPluginReleaseEntries
} from '../scripts/verify-release.mjs';

describe('Template release contract', () => {
  it('requires the tag and all four project versions to match', () => {
    expect(assertVersionAlignment({
      tagName: 'v0.1.0-alpha.1',
      packageVersion: '0.1.0-alpha.1',
      tauriVersion: '0.1.0-alpha.1',
      serviceCargoVersion: '0.1.0-alpha.1',
      tauriCargoVersion: '0.1.0-alpha.1'
    })).toBe('0.1.0-alpha.1');

    expect(() => assertVersionAlignment({
      tagName: 'v0.1.0-alpha.1',
      packageVersion: '0.1.0-alpha.0',
      tauriVersion: '0.1.0-alpha.1',
      serviceCargoVersion: '0.1.0-alpha.1',
      tauriCargoVersion: '0.1.0-alpha.1'
    })).toThrow(/must all match/);
  });

  it('requires exactly five installers and five plugin packages', () => {
    const assets = expectedReleaseAssets('0.1.0-alpha.1');

    expect(assets).toHaveLength(10);
    expect(assets).toContain('AT.Template_0.1.0-alpha.1_windows_x86_64.exe');
    expect(assets).toContain('AT.Template_0.1.0-alpha.1_linux_aarch64.atpkg');
    expect(assets).toContain('AT.Template_0.1.0-alpha.1_macos_x86_64.dmg');
  });

  it('audits the service, PSD bridge, licenses, UI, manifest, and signature in every plugin asset', () => {
    expect(requiredPluginReleaseEntries('linux')).toEqual([
      'LICENSE',
      'THIRD_PARTY_NOTICES.md',
      'licenses/Pillow-HPND.txt',
      'licenses/PyInstaller-GPL-2.0-or-later-with-bootloader-exception.txt',
      'licenses/psd-tools-MIT.txt',
      'manifest.json',
      'manifest.sig',
      'native/attemplate-service',
      'native/psd-bridge',
      'ui/index.html'
    ]);
    expect(requiredPluginReleaseEntries('windows')).toContain('native/psd-bridge.exe');
  });

  it('rejects a plugin manifest with a wrong target label or missing PSD bridge', () => {
    const manifest = {
      appId: 'com.attson.template',
      version: '0.1.0',
      target: { os: 'linux', arch: 'aarch64' },
      hostApi: { min: '2.0.0', max: '2.x' },
      permissions: ['host.theme.read', 'host.template.project'],
      nativeService: {
        entry: 'native/attemplate-service',
        version: '0.1.0',
        protocolVersion: 1
      },
      files: {
        'native/attemplate-service': 'a'.repeat(64),
        'native/psd-bridge': 'b'.repeat(64)
      }
    };

    expect(() => assertPluginReleaseManifest(manifest, {
      fileName: 'AT.Template_0.1.0_linux_aarch64.atpkg',
      version: '0.1.0',
      os: 'linux',
      arch: 'aarch64'
    })).not.toThrow();
    expect(() => assertPluginReleaseManifest(manifest, {
      fileName: 'AT.Template_0.1.0_linux_x86_64.atpkg',
      version: '0.1.0',
      os: 'linux',
      arch: 'x86_64'
    })).toThrow(/invalid Template manifest/);
    expect(() => assertPluginReleaseManifest({
      ...manifest,
      files: { 'native/attemplate-service': 'a'.repeat(64) }
    }, {
      fileName: 'AT.Template_0.1.0_linux_aarch64.atpkg',
      version: '0.1.0',
      os: 'linux',
      arch: 'aarch64'
    })).toThrow(/invalid Template manifest/);
  });

  it('declares the tag-only five-target pipeline with tests before builds', () => {
    const workflow = readFileSync('.github/workflows/release.yml', 'utf8');

    for (const target of [
      'aarch64-apple-darwin',
      'x86_64-apple-darwin',
      'aarch64-unknown-linux-gnu',
      'x86_64-unknown-linux-gnu',
      'x86_64-pc-windows-msvc'
    ]) expect(workflow).toContain(target);
    expect(workflow).toContain('needs: test');
    expect(workflow).toContain('python/requirements-build.txt');
    expect(workflow).toContain('pnpm stage:service --release');
    expect(workflow).toContain('pnpm tauri:build -- --target ${{ matrix.target }}');
    expect(workflow).toContain('pnpm package:plugin');
    expect(workflow).toContain('ATTEMPLATE_PUBLISHER_PRIVATE_KEY');
    expect(workflow).toContain("if: startsWith(github.ref, 'refs/tags/v')");
    expect(workflow).toContain('scripts/verify-release.mjs assets');
    expect(workflow).toContain('gh release create');
    expect(workflow).not.toContain('youtube');
    expect(workflow).not.toContain('QuickJS');
  });

  it('launches Tauri directly and preserves encoded release flags', () => {
    const launcher = readFileSync('scripts/tauri-build.mjs', 'utf8');
    const cargoEnvironment = readFileSync('scripts/release-cargo-env.mjs', 'utf8');

    expect(launcher).toContain("require.resolve('@tauri-apps/cli/tauri.js')");
    expect(launcher).toContain('spawnSync(process.execPath');
    expect(launcher).not.toContain('pnpm.cmd');
    expect(cargoEnvironment).toContain('CARGO_ENCODED_RUSTFLAGS');
    expect(cargoEnvironment).toContain('--remap-path-prefix=');
  });
});
