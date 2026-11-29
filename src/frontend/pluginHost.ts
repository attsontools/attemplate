import type {
  PickedTemplateFile,
  TemplateHost,
  TemplateMethod,
  TemplatePreferenceKey
} from './host';

const APP_ID = 'com.attson.template';
const REQUIRED_CAPABILITIES = ['host.theme.read', 'host.template.project'] as const;

interface PluginConnection {
  handshake(): Promise<{ theme: 'dark' | 'light'; capabilities: string[] }>;
  call(method: string, params?: unknown): Promise<unknown>;
  onThemeChange?(listener: (theme: 'dark' | 'light') => void): () => void;
  close(): void;
}

type ConnectPlugin = (appId: string) => Promise<PluginConnection>;

export function createPluginHost(
  connect: ConnectPlugin,
  dependencies: { applyTheme(theme: 'dark' | 'light'): void } = { applyTheme() {} }
): TemplateHost {
  let connection: PluginConnection | null = null;
  let removeThemeListener: (() => void) | null = null;

  function requireConnection() {
    if (!connection) throw new Error('TEMPLATE_SERVICE_NOT_CONNECTED');
    return connection;
  }

  async function request<T>(method: TemplateMethod, params: unknown = {}): Promise<T> {
    return await requireConnection().call('host.template.project', { method, params }) as T;
  }

  return {
    async ready() {
      removeThemeListener?.();
      removeThemeListener = null;
      connection?.close();
      connection = await connect(APP_ID);
      const handshake = await connection.handshake();
      const missing = REQUIRED_CAPABILITIES.find(
        (capability) => !handshake.capabilities.includes(capability)
      );
      if (missing) {
        connection.close();
        connection = null;
        throw new Error(`HOST_PERMISSION_DENIED: ${missing}`);
      }
      dependencies.applyTheme(handshake.theme);
      removeThemeListener = connection.onThemeChange?.(dependencies.applyTheme) ?? null;
    },
    request,
    async pickFiles(kind, multiple) {
      const result = asRecord(
        await requireConnection().call('host.template.pickFiles', { kind, multiple })
      );
      if (result.cancelled === true) return [];
      if (result.cancelled !== false || !Array.isArray(result.files)) throw invalidResponse();
      return result.files.map(parsePickedFile);
    },
    async pickDirectory() {
      const result = asRecord(await requireConnection().call('host.template.pickDirectory', {}));
      if (result.cancelled === true) return null;
      if (
        result.cancelled !== false
        || typeof result.token !== 'string'
        || typeof result.name !== 'string'
      ) throw invalidResponse();
      return { token: result.token, name: result.name };
    },
    assetUrl(value) {
      if (!value.startsWith('data:')) throw new Error('TEMPLATE_PREVIEW_URL_INVALID');
      return value;
    },
    async getPreference(key) {
      const result = asRecord(await request('template.settings.get', { key }));
      if (result.value !== null && typeof result.value !== 'string') throw invalidResponse();
      return result.value;
    },
    async setPreference(key, value) {
      const result = asRecord(await request('template.settings.update', { key, value }));
      if (result.updated !== true) throw invalidResponse();
    },
    async dispose() {
      removeThemeListener?.();
      removeThemeListener = null;
      connection?.close();
      connection = null;
    }
  };
}

function parsePickedFile(value: unknown): PickedTemplateFile {
  const file = asRecord(value);
  if (typeof file.token !== 'string' || typeof file.name !== 'string') throw invalidResponse();
  return { token: file.token, name: file.name };
}

function asRecord(value: unknown): Record<string, unknown> {
  if (!value || typeof value !== 'object' || Array.isArray(value)) throw invalidResponse();
  return value as Record<string, unknown>;
}

function invalidResponse() {
  return new Error('TEMPLATE_HOST_RESPONSE_INVALID');
}

