import { describe, expect, it } from 'vitest';

import { createPluginHost } from '../src/frontend/pluginHost';

const capabilities = ['host.theme.read', 'host.template.project'];

describe('plugin template host', () => {
  it('applies the handshake theme and later Host theme changes', async () => {
    const themes: string[] = [];
    let notifyTheme: ((theme: 'dark' | 'light') => void) | undefined;
    const host = createPluginHost(async () => ({
      handshake: async () => ({ theme: 'light' as const, capabilities }),
      call: async () => ({}),
      onThemeChange(listener) {
        notifyTheme = listener;
        return () => { notifyTheme = undefined; };
      },
      close() {}
    }), { applyTheme: (theme) => themes.push(theme) });

    await host.ready();
    notifyTheme?.('dark');

    expect(themes).toEqual(['light', 'dark']);
    host.dispose();
    expect(notifyTheme).toBeUndefined();
  });

  it('routes template requests and one-use picker tokens through Host API 2.x', async () => {
    const calls: Array<[string, unknown]> = [];
    let closed = false;
    const host = createPluginHost(async (appId) => {
      expect(appId).toBe('com.attson.template');
      return {
        handshake: async () => ({ theme: 'dark' as const, capabilities }),
        async call(method: string, params?: unknown) {
          calls.push([method, params]);
          if (method === 'host.template.pickFiles') {
            return { cancelled: false, files: [{ token: 'file-1', name: 'hero.psd' }] };
          }
          if (method === 'host.template.pickDirectory') {
            return { cancelled: false, token: 'directory-1', name: 'Exports' };
          }
          if (method === 'host.template.project') return [{ id: 'template-1' }];
          throw new Error(`unexpected method: ${method}`);
        },
        close() { closed = true; }
      };
    });

    await expect(host.ready()).resolves.toBeUndefined();
    await expect(host.request('template.templates.list', {}))
      .resolves.toEqual([{ id: 'template-1' }]);
    await expect(host.pickFiles('psd', false))
      .resolves.toEqual([{ token: 'file-1', name: 'hero.psd' }]);
    await expect(host.pickDirectory())
      .resolves.toEqual({ token: 'directory-1', name: 'Exports' });

    expect(calls).toEqual([
      ['host.template.project', { method: 'template.templates.list', params: {} }],
      ['host.template.pickFiles', { kind: 'psd', multiple: false }],
      ['host.template.pickDirectory', {}]
    ]);

    host.dispose();
    expect(closed).toBe(true);
  });

  it('stores preferences in the native service and rejects local preview paths', async () => {
    const projectCalls: unknown[] = [];
    const host = createPluginHost(async () => ({
      handshake: async () => ({ theme: 'light' as const, capabilities }),
      async call(method: string, params?: unknown) {
        if (method !== 'host.template.project') throw new Error('unexpected method');
        projectCalls.push(params);
        const request = params as { method: string };
        return request.method === 'template.settings.get' ? { value: '1' } : { updated: true };
      },
      close() {}
    }));

    await host.ready();
    await expect(host.getPreference('propsCollapsed')).resolves.toBe('1');
    await expect(host.setPreference('propsCollapsed', '0')).resolves.toBeUndefined();
    expect(projectCalls).toEqual([
      { method: 'template.settings.get', params: { key: 'propsCollapsed' } },
      { method: 'template.settings.update', params: { key: 'propsCollapsed', value: '0' } }
    ]);
    expect(host.assetUrl('data:image/png;base64,AA==')).toBe('data:image/png;base64,AA==');
    expect(() => host.assetUrl('/Users/example/secret.png')).toThrow('TEMPLATE_PREVIEW_URL_INVALID');
  });

  it('refuses a Host session missing the template capability', async () => {
    let closed = false;
    const host = createPluginHost(async () => ({
      handshake: async () => ({ theme: 'dark' as const, capabilities: ['host.theme.read'] }),
      call: async () => ({}),
      close() { closed = true; }
    }));

    await expect(host.ready()).rejects.toThrow('HOST_PERMISSION_DENIED: host.template.project');
    expect(closed).toBe(true);
  });
});

