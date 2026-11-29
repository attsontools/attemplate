import { describe, expect, it } from 'vitest';

import { createStandaloneHost } from '../src/frontend/standaloneHost';

describe('standalone template host', () => {
  it('connects to the local service and maps desktop selections to service tokens', async () => {
    const invokes: Array<[string, unknown]> = [];
    const host = createStandaloneHost({
      async invoke(command, args) {
        invokes.push([command, args]);
        if (command === 'template_service_request') return [{ id: 'template-1' }];
        return null;
      },
      async open(options) {
        if ('directory' in options && options.directory) return '/tmp/exports';
        return options.multiple ? ['/tmp/a.png', '/tmp/b.png'] : '/tmp/hero.psd';
      },
      convertFileSrc: (path) => `asset://${path}`
    });

    await host.ready();
    await expect(host.request('template.templates.list', {}))
      .resolves.toEqual([{ id: 'template-1' }]);
    await expect(host.pickFiles('image', true)).resolves.toEqual([
      { token: '/tmp/a.png', name: 'a.png', previewUrl: 'asset:///tmp/a.png' },
      { token: '/tmp/b.png', name: 'b.png', previewUrl: 'asset:///tmp/b.png' }
    ]);
    await expect(host.pickDirectory())
      .resolves.toEqual({ token: '/tmp/exports', name: 'exports' });
    host.dispose();

    expect(invokes).toEqual([
      ['template_service_connect', undefined],
      ['template_service_request', { method: 'template.templates.list', params: {} }],
      ['template_service_disconnect', undefined]
    ]);
  });

  it('uses service-backed preferences and converts only absolute standalone asset paths', async () => {
    const requests: unknown[] = [];
    const host = createStandaloneHost({
      async invoke(command, args) {
        if (command !== 'template_service_request') return null;
        requests.push(args);
        const request = args as { method: string };
        return request.method === 'template.settings.get' ? { value: null } : { updated: true };
      },
      async open() { return null; },
      convertFileSrc: (path) => `asset://${path}`
    });

    await expect(host.getPreference('propsCollapsed')).resolves.toBeNull();
    await expect(host.setPreference('propsCollapsed', '1')).resolves.toBeUndefined();
    expect(host.assetUrl('/tmp/output.png')).toBe('asset:///tmp/output.png');
    expect(host.assetUrl('data:image/png;base64,AA==')).toBe('data:image/png;base64,AA==');
    expect(requests).toEqual([
      { method: 'template.settings.get', params: { key: 'propsCollapsed' } },
      { method: 'template.settings.update', params: { key: 'propsCollapsed', value: '1' } }
    ]);
  });

  it('settles disposal when the local service is already unavailable', async () => {
    const host = createStandaloneHost({
      async invoke(command) {
        if (command === 'template_service_disconnect') throw new Error('service unavailable');
        return null;
      },
      async open() { return null; },
      convertFileSrc: (path) => path
    });

    await expect(host.dispose()).resolves.toBeUndefined();
  });
});
