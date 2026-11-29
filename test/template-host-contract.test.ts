import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const componentDirectory = resolve('src/components/ecommerce');

describe('template editor host boundary', () => {
  it('keeps desktop APIs and local paths behind TemplateHost', () => {
    const forbidden = [
      '@tauri-apps/api/core',
      '@tauri-apps/plugin-dialog',
      'localStorage',
      'convertFileSrc',
      'sourcePath',
      'filePath'
    ];
    const source = readdirSync(componentDirectory)
      .filter((name) => name.endsWith('.vue'))
      .map((name) => readFileSync(resolve(componentDirectory, name), 'utf8'))
      .join('\n');

    for (const value of forbidden) expect(source, value).not.toContain(value);
  });

  it('waits for TemplateHost before loading service-backed editor state', () => {
    const source = readFileSync(resolve(componentDirectory, 'TemplateTool.vue'), 'utf8');

    expect(source).toContain("import { host } from '@runtime-host'");
    expect(source).toContain('await host.ready()');
    expect(source.indexOf('await host.ready()')).toBeLessThan(
      source.indexOf("host.request<TemplateSummary[]>('template.templates.list'")
    );
  });
});
