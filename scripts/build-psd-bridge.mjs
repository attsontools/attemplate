import { chmodSync, copyFileSync, existsSync, mkdirSync, rmSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';

const target = process.env.TAURI_ENV_TARGET_TRIPLE || process.argv[2];
if (!target) {
  console.error('TAURI_ENV_TARGET_TRIPLE or an explicit target triple is required');
  process.exit(1);
}

const targetArch = target.startsWith('aarch64-') ? 'arm64' : target.startsWith('x86_64-') ? 'x64' : null;
if (!targetArch) {
  console.error(`Unsupported PSD bridge target: ${target}`);
  process.exit(1);
}

const isWindows = target.includes('windows');
const name = `psd-bridge-${target}`;
const binariesDir = resolve('src-tauri/binaries');
const output = resolve(binariesDir, `${name}${isWindows ? '.exe' : ''}`);
const injected = process.env.ATTEMPLATE_PSD_BRIDGE_PATH;
const python = process.env.PYTHON || (process.platform === 'win32' ? 'python' : 'python3');

mkdirSync(binariesDir, { recursive: true });
rmSync(output, { force: true });

if (injected) {
  copyFileSync(resolve(injected), output);
} else {
  if (process.arch !== targetArch) {
    console.error(`PyInstaller cannot cross-compile from ${process.arch} to ${targetArch}; use a native runner`);
    process.exit(1);
  }
  const workDir = resolve('target/pyinstaller', target);
  const script = resolve('python/psd_template_bridge.py');
  mkdirSync(workDir, { recursive: true });
  const result = spawnSync(
    python,
    [
      '-m',
      'PyInstaller',
      '--noconfirm',
      '--clean',
      '--onefile',
      '--noupx',
      '--collect-all',
      'psd_tools',
      '--collect-submodules',
      'scipy._external.array_api_compat',
      '--name',
      name,
      '--distpath',
      binariesDir,
      '--workpath',
      workDir,
      '--specpath',
      workDir,
      script
    ],
    { stdio: 'inherit' }
  );
  if (result.error) {
    console.error(`Failed to start ${python}: ${result.error.message}`);
    process.exit(1);
  }
  if (result.status !== 0) process.exit(result.status || 1);
}

if (!existsSync(output)) {
  console.error('PSD bridge build did not produce the expected target binary');
  process.exit(1);
}
if (!isWindows) chmodSync(output, 0o755);

const smoke = spawnSync(output, ['--help'], { encoding: 'utf8' });
if (smoke.status !== 0) {
  console.error(smoke.stderr || smoke.stdout || 'PSD bridge smoke test failed');
  process.exit(smoke.status || 1);
}
console.log(`PSD bridge ready: ${output}`);
const imported = spawnSync(python, ['python/verify_psd_bridge.py', output], { stdio: 'inherit' });
if (imported.error) throw imported.error;
if (imported.status !== 0) process.exit(imported.status || 1);
