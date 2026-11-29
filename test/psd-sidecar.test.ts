import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

describe('PSD bridge ownership and staging', () => {
  it('builds and stages the application-owned bridge for an explicit target', () => {
    expect(existsSync('python/psd_template_bridge.py')).toBe(true);
    expect(existsSync('python/requirements-build.txt')).toBe(true);
    expect(existsSync('scripts/build-psd-bridge.mjs')).toBe(true);

    const packageJson = JSON.parse(readFileSync('package.json', 'utf8')) as {
      scripts?: Record<string, string>;
    };
    const builder = readFileSync('scripts/build-psd-bridge.mjs', 'utf8');
    const requirements = readFileSync('python/requirements-build.txt', 'utf8');

    expect(packageJson.scripts?.['build:psd-bridge']).toBe('node scripts/build-psd-bridge.mjs');
    expect(requirements).toContain('psd-tools==');
    expect(requirements).toContain('pyinstaller==');
    expect(builder).toContain('ATTEMPLATE_PSD_BRIDGE_PATH');
    expect(builder).toContain("'--onefile'");
    expect(builder).toContain("'--noupx'");
    expect(builder).toContain('python/psd_template_bridge.py');
    expect(builder).toContain('src-tauri/binaries');
    expect(builder).toContain('psd-bridge-${target}');
    expect(builder).not.toContain('ATTOOL_');
    expect(builder).not.toContain('src-tauri/python');
  });
});
