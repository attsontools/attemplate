import { execFileSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { releaseCargoEnv } from './release-cargo-env.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const release = process.argv.includes('--release');
const target = process.env.ATTEMPLATE_RELEASE_TARGET
  || process.env.TAURI_ENV_TARGET_TRIPLE
  || rustHostTarget();
const extension = target.includes('windows') ? '.exe' : '';
const profile = release ? 'release' : 'debug';
const cargoArgs = ['build', '--bin', 'attemplate-service', '--target', target];
if (release) cargoArgs.push('--release');
execFileSync('cargo', cargoArgs, {
  cwd: root,
  env: release ? releaseCargoEnv() : process.env,
  stdio: 'inherit'
});

const binaryDirectory = resolve(root, 'src-tauri', 'binaries');
mkdirSync(binaryDirectory, { recursive: true });
stageExecutable(
  resolve(root, 'target', target, profile, `attemplate-service${extension}`),
  resolve(binaryDirectory, `attemplate-service-${target}${extension}`)
);

const bridgeDestination = resolve(binaryDirectory, `psd-bridge-${target}${extension}`);
if (process.env.ATTEMPLATE_PSD_BRIDGE_PATH) {
  stageExecutable(resolve(process.env.ATTEMPLATE_PSD_BRIDGE_PATH), bridgeDestination);
} else {
  execFileSync(process.execPath, [resolve(root, 'scripts', 'build-psd-bridge.mjs'), target], {
    cwd: root,
    env: process.env,
    stdio: 'inherit'
  });
}

function stageExecutable(source, destination) {
  mkdirSync(dirname(destination), { recursive: true });
  copyFileSync(source, destination);
  if (!extension) chmodSync(destination, 0o755);
}

function rustHostTarget() {
  const output = execFileSync('rustc', ['-vV'], { encoding: 'utf8' });
  const match = output.match(/^host: (.+)$/m);
  if (!match) throw new Error('Unable to determine Rust host target');
  return match[1];
}
