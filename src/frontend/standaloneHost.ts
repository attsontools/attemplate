import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';

import type { TemplateHost, TemplateMethod } from './host';

type OpenOptions =
  | { multiple: boolean; filters: Array<{ name: string; extensions: string[] }> }
  | { directory: true; multiple: false };

export interface StandaloneDependencies {
  invoke(command: string, args?: unknown): Promise<unknown>;
  open(options: OpenOptions): Promise<string | string[] | null>;
  convertFileSrc(path: string): string;
}

export function createStandaloneHost(
  dependencies: StandaloneDependencies = browserDependencies()
): TemplateHost {
  async function request<T>(method: TemplateMethod, params: unknown = {}): Promise<T> {
    return await dependencies.invoke('template_service_request', { method, params }) as T;
  }

  return {
    async ready() {
      await dependencies.invoke('template_service_connect');
    },
    request,
    async pickFiles(kind, multiple) {
      const selected = await dependencies.open({
        multiple,
        filters: [{
          name: kind === 'psd' ? 'PSD' : 'Images',
          extensions: kind === 'psd' ? ['psd'] : ['png', 'jpg', 'jpeg', 'webp']
        }]
      });
      const paths = typeof selected === 'string' ? [selected] : selected ?? [];
      return paths.map((path) => ({
        token: path,
        name: fileName(path),
        ...(kind === 'image' ? { previewUrl: dependencies.convertFileSrc(path) } : {})
      }));
    },
    async pickDirectory() {
      const selected = await dependencies.open({ directory: true, multiple: false });
      if (typeof selected !== 'string') return null;
      return { token: selected, name: fileName(selected) };
    },
    assetUrl(value) {
      return value.startsWith('data:') || value.startsWith('asset:')
        ? value
        : dependencies.convertFileSrc(value);
    },
    async getPreference(key) {
      const result = await request<{ value: string | null }>('template.settings.get', { key });
      return result.value;
    },
    async setPreference(key, value) {
      await request('template.settings.update', { key, value });
    },
    async dispose() {
      await dependencies.invoke('template_service_disconnect').catch(() => undefined);
    }
  };
}

function browserDependencies(): StandaloneDependencies {
  return {
    invoke,
    open: (options) => open(options as Parameters<typeof open>[0]),
    convertFileSrc
  };
}

function fileName(path: string) {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}
