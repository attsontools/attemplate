// @ts-nocheck
import { spawnSync } from 'node:child_process';
import { generateKeyPairSync } from 'node:crypto';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

import {
  assertPayloadSize,
  buildTestPackage,
  createPluginManifest,
  loadPublisherSigningConfig,
  localTestSigningKey,
  pluginPackageFileName,
  requiredPayloadPaths,
  resolveReleaseTarget,
  verifyPluginPackage
} from '../scripts/package-plugin.mjs';

const permissions = ['host.theme.read', 'host.template.project'];
const temporaryRoots: string[] = [];

function payload(target: ReturnType<typeof resolveReleaseTarget>) {
  return Object.fromEntries(
    requiredPayloadPaths(target).map((relative, index) => [
      relative,
      index.toString(16).padStart(64, 'a')
    ])
  );
}

async function fixtureRoot() {
  const root = await mkdtemp(path.join(tmpdir(), 'attemplate-package-test-'));
  temporaryRoots.push(root);
  await mkdir(path.join(root, 'dist-plugin', 'assets'), { recursive: true });
  await mkdir(path.join(root, 'licenses'), { recursive: true });
  await mkdir(path.join(root, 'src-tauri', 'binaries'), { recursive: true });
  await writeFile(path.join(root, 'dist-plugin', 'index.html'), '<main>template</main>');
  await writeFile(path.join(root, 'dist-plugin', 'assets', 'app.js'), 'export {};');
  await writeFile(path.join(root, 'LICENSE'), 'test application license');
  await writeFile(path.join(root, 'THIRD_PARTY_NOTICES.md'), 'test notices');
  for (const license of [
    'Pillow-HPND.txt',
    'PyInstaller-GPL-2.0-or-later-with-bootloader-exception.txt',
    'psd-tools-MIT.txt'
  ]) {
    await writeFile(path.join(root, 'licenses', license), `license: ${license}`);
  }
  return root;
}

afterEach(async () => {
  await Promise.all(temporaryRoots.splice(0).map((root) => rm(root, {
    recursive: true,
    force: true
  })));
});

describe('template plugin package contract', () => {
  it('declares the Template Host API permission and self-owned native runtime', () => {
    const target = resolveReleaseTarget('x86_64-unknown-linux-gnu');
    const files = payload(target);
    const manifest = createPluginManifest({
      version: '0.1.0-alpha.0',
      target,
      publisherKeyId: 'attool-p0-test',
      files
    });

    expect(manifest.appId).toBe('com.attson.template');
    expect(manifest.name).toBe('主图模板');
    expect(manifest.hostApi).toEqual({ min: '2.0.0', max: '2.x' });
    expect(manifest.permissions).toEqual(permissions);
    expect(manifest.nativeService).toEqual({
      entry: 'native/attemplate-service',
      version: '0.1.0-alpha.0',
      sha256: files['native/attemplate-service'],
      protocolVersion: 1
    });
    expect(manifest.files).toHaveProperty('native/psd-bridge');
  });

  it('maps all five release triples to deterministic package and native filenames', () => {
    const expectations = [
      ['aarch64-apple-darwin', 'macos', 'aarch64', 'attemplate-service', 'psd-bridge'],
      ['x86_64-apple-darwin', 'macos', 'x86_64', 'attemplate-service', 'psd-bridge'],
      ['aarch64-unknown-linux-gnu', 'linux', 'aarch64', 'attemplate-service', 'psd-bridge'],
      ['x86_64-unknown-linux-gnu', 'linux', 'x86_64', 'attemplate-service', 'psd-bridge'],
      ['x86_64-pc-windows-msvc', 'windows', 'x86_64', 'attemplate-service.exe', 'psd-bridge.exe']
    ];

    for (const [triple, targetOs, targetArch, serviceFileName, bridgeFileName] of expectations) {
      expect(resolveReleaseTarget(triple)).toEqual({
        targetTriple: triple,
        targetOs,
        targetArch,
        serviceFileName,
        bridgeFileName
      });
      expect(pluginPackageFileName('0.1.0', resolveReleaseTarget(triple)))
        .toBe(`AT.Template_0.1.0_${targetOs}_${targetArch}.atpkg`);
    }
    expect(() => resolveReleaseTarget('wasm32-unknown-unknown')).toThrow(/Unsupported/);
  });

  it('requires the exact non-UI payload while allowing declared UI assets', () => {
    const target = resolveReleaseTarget('x86_64-unknown-linux-gnu');
    expect(requiredPayloadPaths(target)).toEqual([
      'LICENSE',
      'THIRD_PARTY_NOTICES.md',
      'licenses/Pillow-HPND.txt',
      'licenses/PyInstaller-GPL-2.0-or-later-with-bootloader-exception.txt',
      'licenses/psd-tools-MIT.txt',
      'native/attemplate-service',
      'native/psd-bridge',
      'ui/index.html'
    ]);

    const files = { ...payload(target), 'ui/assets/app.js': 'f'.repeat(64) };
    expect(() => createPluginManifest({
      version: '0.1.0-alpha.0', target, publisherKeyId: 'attool-p0-test', files
    })).not.toThrow();
    expect(() => createPluginManifest({
      version: '0.1.0-alpha.0',
      target,
      publisherKeyId: 'attool-p0-test',
      files: { ...files, 'native/unexpected': 'f'.repeat(64) }
    })).toThrow(/unexpected non-UI payload/);
  });

  it('enforces the native and general package file limits', () => {
    expect(() => assertPayloadSize('native/attemplate-service', 128 * 1024 * 1024))
      .not.toThrow();
    expect(() => assertPayloadSize('native/attemplate-service', 128 * 1024 * 1024 + 1))
      .toThrow(/too large/);
    expect(() => assertPayloadSize('ui/assets/app.js', 100 * 1024 * 1024 + 1))
      .toThrow(/too large/);
  });

  it('accepts only a matching Ed25519 Publisher key pair', () => {
    const pair = generateKeyPairSync('ed25519');
    const other = generateKeyPairSync('ed25519');
    const privatePem = pair.privateKey.export({ type: 'pkcs8', format: 'pem' }).toString();
    const publicRaw = Buffer.from(
      pair.publicKey.export({ format: 'jwk' }).x,
      'base64url'
    ).toString('base64');
    const wrongPublicRaw = Buffer.from(
      other.publicKey.export({ format: 'jwk' }).x,
      'base64url'
    ).toString('base64');

    expect(loadPublisherSigningConfig({
      ATTEMPLATE_PUBLISHER_KEY_ID: 'attson-template-2026-01',
      ATTEMPLATE_PUBLISHER_PRIVATE_KEY: privatePem,
      ATTEMPLATE_PUBLISHER_PUBLIC_KEY: publicRaw
    }).keyId).toBe('attson-template-2026-01');
    expect(() => loadPublisherSigningConfig({})).toThrow(/KEY_ID is required/);
    expect(() => loadPublisherSigningConfig({
      ATTEMPLATE_PUBLISHER_KEY_ID: 'attson-template-2026-01',
      ATTEMPLATE_PUBLISHER_PRIVATE_KEY: privatePem,
      ATTEMPLATE_PUBLISHER_PUBLIC_KEY: wrongPublicRaw
    })).toThrow(/does not match/);
  });

  it('builds and verifies all target packages and rejects undeclared archive files', async () => {
    const root = await fixtureRoot();
    for (const triple of [
      'aarch64-apple-darwin',
      'x86_64-apple-darwin',
      'aarch64-unknown-linux-gnu',
      'x86_64-unknown-linux-gnu',
      'x86_64-pc-windows-msvc'
    ]) {
      const target = resolveReleaseTarget(triple);
      const extension = target.targetOs === 'windows' ? '.exe' : '';
      await writeFile(
        path.join(root, 'src-tauri', 'binaries', `attemplate-service-${triple}${extension}`),
        `service:${triple}`
      );
      await writeFile(
        path.join(root, 'src-tauri', 'binaries', `psd-bridge-${triple}${extension}`),
        `bridge:${triple}`
      );
      const result = await buildTestPackage({ root, version: '0.1.0', targetTriple: triple });
      expect(path.basename(result.output)).toBe(pluginPackageFileName('0.1.0', target));
    }

    const target = resolveReleaseTarget('aarch64-apple-darwin');
    const packagePath = path.join(root, 'artifacts', pluginPackageFileName('0.1.0', target));
    await writeFile(path.join(root, 'rogue.txt'), 'not declared by manifest');
    const zip = spawnSync('zip', ['-q', packagePath, 'rogue.txt'], { cwd: root });
    expect(zip.status).toBe(0);
    await expect(verifyPluginPackage(
      packagePath,
      localTestSigningKey().publicKey,
      { version: '0.1.0', publisherKeyId: 'attool-p0-test', target }
    )).rejects.toThrow(/do not match the manifest/);
  });
});
