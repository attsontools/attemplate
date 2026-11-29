export type TemplateMethod =
  | 'template.templates.list'
  | 'template.templates.load'
  | 'template.templates.save'
  | 'template.templates.rename'
  | 'template.templates.delete'
  | 'template.psd.import'
  | 'template.assets.import'
  | 'template.assets.save'
  | 'template.assets.list'
  | 'template.assets.delete'
  | 'template.batch.sources.register'
  | 'template.batch.run'
  | 'template.batch.save'
  | 'template.settings.get'
  | 'template.settings.update';

export interface PickedTemplateFile {
  token: string;
  name: string;
  previewUrl?: string;
}

export type TemplatePreferenceKey = 'propsCollapsed';

export interface TemplateHost {
  ready(): Promise<void>;
  request<T>(method: TemplateMethod, params?: unknown): Promise<T>;
  pickFiles(kind: 'psd' | 'image', multiple: boolean): Promise<PickedTemplateFile[]>;
  pickDirectory(): Promise<{ token: string; name: string } | null>;
  assetUrl(value: string): string;
  getPreference(key: TemplatePreferenceKey): Promise<string | null>;
  setPreference(key: TemplatePreferenceKey, value: string): Promise<void>;
  dispose(): Promise<void>;
}

