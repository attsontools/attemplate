import { spawnSync } from 'node:child_process';
import { readFile, readdir, stat } from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const TARGETS = [
  ['linux', 'aarch64', 'deb'],
  ['linux', 'x86_64', 'deb'],
  ['macos', 'aarch64', 'dmg'],
  ['macos', 'x86_64', 'dmg'],
  ['windows', 'x86_64', 'exe']
];

export function assertVersionAlignment({
  tagName,
  packageVersion,
  tauriVersion,
  serviceCargoVersion,
  tauriCargoVersion
}) {
  const version = versionFromTag(tagName);
  if ([packageVersion, tauriVersion, serviceCargoVersion, tauriCargoVersion]
    .some((candidate) => candidate !== version)) {
    throw new Error(`package, Tauri, service Cargo, and app Cargo versions must all match ${tagName}`);
  }
  return version;
}

export function expectedReleaseAssets(version) {
  requireSemver(version);
  return TARGETS.flatMap(([os, arch, extension]) => [
    `AT.Template_${version}_${os}_${arch}.atpkg`,
    `AT.Template_${version}_${os}_${arch}.${extension}`
  ]).sort();
}

export function requiredPluginReleaseEntries(os) {
  const extension = os === 'windows' ? '.exe' : '';
  return [
    'LICENSE',
    'THIRD_PARTY_NOTICES.md',
    'licenses/Pillow-HPND.txt',
    'licenses/PyInstaller-GPL-2.0-or-later-with-bootloader-exception.txt',
    'licenses/psd-tools-MIT.txt',
    'manifest.json',
    'manifest.sig',
    `native/attemplate-service${extension}`,
    `native/psd-bridge${extension}`,
    'ui/index.html'
  ].sort();
}

export async function verifyReleaseAssets(directory, version) {
  const expected = expectedReleaseAssets(version);
  const entries = await readdir(directory, { withFileTypes: true });
  const actual = entries.map((entry) => entry.name).sort();
  if (JSON.stringify(actual) !== JSON.stringify(expected) || entries.some((entry) => !entry.isFile())) {
    throw new Error(`Release directory must contain the exact release asset set:\n${expected.join('\n')}`);
  }
  for (const fileName of actual) {
    const filePath = path.join(directory, fileName);
    if ((await stat(filePath)).size < 1) throw new Error(`Release asset is empty: ${fileName}`);
    if (fileName.endsWith('.atpkg')) {
      const target = TARGETS.find(([os, arch]) => (
        fileName === `AT.Template_${version}_${os}_${arch}.atpkg`
      ));
      if (!target) throw new Error(`Unsupported plugin release target: ${fileName}`);
      verifyPluginReleaseAsset(filePath, target[0], target[1], version);
    }
  }
}

function verifyPluginReleaseAsset(filePath, os, arch, version) {
  const listed = runUnzip(['-Z1', filePath]).trim().split(/\r?\n/).filter(Boolean).sort();
  for (const required of requiredPluginReleaseEntries(os)) {
    if (!listed.includes(required)) throw new Error(`${path.basename(filePath)} is missing ${required}`);
  }
  const manifest = JSON.parse(runUnzip(['-p', filePath, 'manifest.json']));
  assertPluginReleaseManifest(manifest, {
    fileName: path.basename(filePath),
    version,
    os,
    arch
  });
}

export function assertPluginReleaseManifest(manifest, expected) {
  const nativeExtension = expected.os === 'windows' ? '.exe' : '';
  const service = `native/attemplate-service${nativeExtension}`;
  const bridge = `native/psd-bridge${nativeExtension}`;
  if (
    manifest.appId !== 'com.attson.template'
    || manifest.version !== expected.version
    || manifest.target?.os !== expected.os
    || manifest.target?.arch !== expected.arch
    || manifest.hostApi?.min !== '2.0.0'
    || manifest.hostApi?.max !== '2.x'
    || JSON.stringify(manifest.permissions) !== JSON.stringify([
      'host.theme.read',
      'host.template.project'
    ])
    || manifest.nativeService?.entry !== service
    || manifest.nativeService?.version !== expected.version
    || manifest.nativeService?.protocolVersion !== 1
    || !manifest.files?.[service]
    || !manifest.files?.[bridge]
  ) {
    throw new Error(`${expected.fileName} has an invalid Template manifest`);
  }
}

function runUnzip(args) {
  const result = spawnSync('unzip', args, { encoding: 'utf8' });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(result.stderr || 'unzip failed');
  return result.stdout;
}

async function verifyProjectVersions(root, tagName) {
  const packageJson = JSON.parse(await readFile(path.join(root, 'package.json'), 'utf8'));
  const tauriConfig = JSON.parse(await readFile(path.join(root, 'src-tauri', 'tauri.conf.json'), 'utf8'));
  return assertVersionAlignment({
    tagName,
    packageVersion: packageJson.version,
    tauriVersion: tauriConfig.version,
    serviceCargoVersion: await readCargoVersion(path.join(root, 'Cargo.toml')),
    tauriCargoVersion: await readCargoVersion(path.join(root, 'src-tauri', 'Cargo.toml'))
  });
}

async function readCargoVersion(filePath) {
  const cargoToml = await readFile(filePath, 'utf8');
  const version = /^\[package\][\s\S]*?^version\s*=\s*"([^"]+)"/m.exec(cargoToml)?.[1];
  if (!version) throw new Error(`Unable to read Cargo package version from ${filePath}`);
  return version;
}

function versionFromTag(tagName) {
  if (typeof tagName !== 'string' || !tagName.startsWith('v')) {
    throw new Error('Release tag must be a v-prefixed SemVer');
  }
  const version = tagName.slice(1);
  requireSemver(version);
  return version;
}

function requireSemver(version) {
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-((?:0|[1-9]\d*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9]\d*|[0-9]*[A-Za-z-][0-9A-Za-z-]*))*))?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/.test(version)) {
    throw new Error(`Invalid SemVer: ${version}`);
  }
}

async function main([command, ...args]) {
  const root = path.resolve(import.meta.dirname, '..');
  if (command === 'versions' && args.length === 1) {
    console.log(`Release versions match ${await verifyProjectVersions(root, args[0])}`);
    return;
  }
  if (command === 'assets' && args.length === 2) {
    await verifyReleaseAssets(args[0], args[1]);
    console.log(`Release asset set matches ${args[1]}`);
    return;
  }
  throw new Error('Usage: verify-release.mjs versions <tag> | assets <directory> <version>');
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await main(process.argv.slice(2));
}
