/** 应用设置（翻译接口 / 元数据获取），存储于 localStorage。
 *  翻译与元数据请求均由后端代理（/api/translate、/api/metadata/search）发起，
 *  前端只保存各接口的启用状态与连接配置。 */


export interface TranslationProviderConfig {
  id: string
  label: string
  enabled: boolean
  endpoint: string
  key: string
  model: string
}

export interface MetadataProviderConfig {
  id: string
  label: string
  enabled: boolean
  endpoint: string
  key: string
}

/** 条目分类：小说 / 电影 / 剧集。每个分类下有独立的数据源列表。 */
export type MetadataCategoryId = 'novels' | 'movies' | 'shows'

export const METADATA_CATEGORY_IDS: MetadataCategoryId[] = ['novels', 'movies', 'shows']

export interface AppSettings {
  translation: TranslationProviderConfig[]
  /** 按分类分组的数据源：一个分类下有多个源 */
  metadata: Record<MetadataCategoryId, MetadataProviderConfig[]>
}

const STORAGE_KEY = 'source-library-settings'

export const DEFAULT_SETTINGS: AppSettings = {
  translation: [
    { id: 'mymemory', label: 'MyMemory', enabled: true, endpoint: '', key: '', model: '' },
    { id: 'google2', label: 'Google2', enabled: false, endpoint: '', key: '', model: '' },
    { id: 'openai', label: 'OpenAI', enabled: false, endpoint: '', key: '', model: '' },
    { id: 'deepl', label: 'DeepL', enabled: false, endpoint: '', key: '', model: '' },
  ],
  metadata: {
    novels: [{ id: 'bangumi', label: 'Bangumi', enabled: true, endpoint: '', key: '' }],
    movies: [
      { id: 'bangumi', label: 'Bangumi', enabled: true, endpoint: '', key: '' },
      { id: 'tmdb', label: 'TMDB', enabled: false, endpoint: '', key: '' },
    ],
    shows: [
      { id: 'bangumi', label: 'Bangumi', enabled: true, endpoint: '', key: '' },
      { id: 'tmdb', label: 'TMDB', enabled: false, endpoint: '', key: '' },
    ],
  },
}

export function loadSettings(): AppSettings {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (!raw) return structuredClone(DEFAULT_SETTINGS)
    const parsed = JSON.parse(raw) as Partial<AppSettings>
    const translation = DEFAULT_SETTINGS.translation.map((defaultEntry) => ({
      ...defaultEntry,
      ...parsed.translation?.find((entry) => entry.id === defaultEntry.id),
    }))
    // 翻译接口互斥：多个启用时只保留第一个
    const firstEnabled = translation.findIndex((entry) => entry.enabled)
    if (firstEnabled >= 0) {
      for (const entry of translation) entry.enabled = entry.id === translation[firstEnabled]!.id
    }
    return {
      translation,
      metadata: migrateMetadata(parsed.metadata),
    }
  } catch {
    return structuredClone(DEFAULT_SETTINGS)
  }
}

/** 兼容旧版存储：旧格式为「一个源带多个分类」的数组，新格式按分类分组。 */
function migrateMetadata(
  raw: unknown,
): Record<MetadataCategoryId, MetadataProviderConfig[]> {
  const merged = structuredClone(DEFAULT_SETTINGS.metadata)
  const perCategory: Record<MetadataCategoryId, MetadataProviderConfig[]> = {
    novels: [],
    movies: [],
    shows: [],
  }
  if (Array.isArray(raw)) {
    // 旧格式：{ id, label, enabled, endpoint, key, categories: string[] }
    for (const entry of raw as Array<MetadataProviderConfig & { categories?: string[] }>) {
      for (const category of entry.categories ?? []) {
        if (category in perCategory) {
          perCategory[category as MetadataCategoryId].push({
            id: entry.id,
            label: entry.label,
            enabled: entry.enabled,
            endpoint: entry.endpoint,
            key: entry.key,
          })
        }
      }
    }
  } else if (raw && typeof raw === 'object') {
    // 新格式：{ novels: MetadataProviderConfig[], ... }
    for (const category of METADATA_CATEGORY_IDS) {
      const list = (raw as Record<string, unknown>)[category]
      if (Array.isArray(list)) perCategory[category] = list as MetadataProviderConfig[]
    }
  }
  for (const category of METADATA_CATEGORY_IDS) {
    merged[category] = merged[category].map((defaultEntry) => ({
      ...defaultEntry,
      ...perCategory[category].find((entry) => entry.id === defaultEntry.id),
    }))
  }
  return merged
}

export function saveSettings(settings: AppSettings): void {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(settings))
}

/** 调用后端翻译代理：默认取第一个启用的接口，也可指定 providerId 强制使用某个接口。 */
export async function translateText(
  text: string,
  targetLanguage: string,
  providerId?: string,
  sourceLanguage?: string,
): Promise<string> {
  const settings = loadSettings()
  const provider = providerId
    ? settings.translation.find((entry) => entry.id === providerId)
    : settings.translation.find((entry) => entry.enabled)
  if (!provider) throw new Error('尚未启用任何翻译接口，请先到「设置」中启用一个。')
  let response: Response
  try {
    response = await fetch('/api/translate', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({
        provider: provider.id,
        text,
        target: targetLanguage,
        source: sourceLanguage?.trim() || undefined,
        endpoint: provider.endpoint.trim() || undefined,
        key: provider.key.trim() || undefined,
        model: provider.model.trim() || undefined,
      }),
    })
  } catch (error) {
    throw new Error(`翻译请求失败：${error instanceof Error ? error.message : String(error)}`)
  }
  const payload = (await response.json()) as { text?: string; error?: { message?: string } }
  if (!response.ok || typeof payload.text !== 'string') {
    throw new Error(payload.error?.message ?? `翻译接口错误：${response.status}`)
  }
  const result = payload.text.trim()
  if (!result) throw new Error('翻译接口返回为空。')
  return result
}

/** 调用后端元数据搜索代理：返回候选条目列表。keyword 与 id 至少提供其一。 */
export async function searchMetadata(
  source: string,
  keyword: string,
  provider: MetadataProviderConfig,
  id?: string,
): Promise<MetadataCandidate[]> {
  let response: Response
  try {
    const query = new URLSearchParams({
      source,
      keyword,
    })
    if (id?.trim()) query.set('id', id.trim())
    if (provider.endpoint.trim()) query.set('endpoint', provider.endpoint.trim())
    if (provider.key.trim()) query.set('key', provider.key.trim())
    response = await fetch(`/api/metadata/search?${query.toString()}`)
  } catch (error) {
    throw new Error(`搜索请求失败：${error instanceof Error ? error.message : String(error)}`)
  }
  const payload = (await response.json()) as {
    items?: MetadataCandidate[]
    error?: { message?: string }
  }
  if (!response.ok) {
    throw new Error(payload.error?.message ?? `搜索接口错误：${response.status}`)
  }
  return payload.items ?? []
}

export interface MetadataCandidate {
  source_id: string
  title: string
  title_cn?: string
  date?: string
  summary?: string
  image?: string
  url?: string
}
