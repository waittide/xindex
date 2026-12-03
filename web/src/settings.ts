/** 应用设置（翻译接口 / 元数据获取），存储于 localStorage。
 *  provider 列表与配置字段由后端 `GET /api/providers` 注册表提供，
 *  前端只保存各 provider 的启用状态与配置值（endpoint / key 等）。
 *  翻译与元数据请求均由后端代理（/api/translate、/api/metadata/search）发起。 */

/** 条目分类：小说 / 电影 / 剧集。每个分类下有独立的数据源列表。 */
export type MetadataCategoryId = 'novels' | 'movies' | 'shows'

export const METADATA_CATEGORY_IDS: MetadataCategoryId[] = ['novels', 'movies', 'shows']

export type ProviderKind = 'translate' | 'metadata'

/** provider 的一个配置字段（来自注册表 config[]）。 */
export interface ProviderField {
  key: string
  label?: string
  type?: 'text' | 'password' | string
  default?: string
  required?: boolean
}

/** 注册表中的一个 provider（内嵌或插件声明）。 */
export interface RegisteredProvider {
  id: string
  name: string
  version?: string
  kind: ProviderKind | string
  categories?: MetadataCategoryId[]
  config?: ProviderField[]
  source?: string
}

/** 单个 provider 的持久化状态：启用开关（翻译互斥）+ 元数据分类开关 + 配置值。 */
export interface ProviderValues {
  /** 翻译：是否启用（同一时刻至多一个）。 */
  enabled: boolean
  /** 元数据：分类 → 是否启用（同一 provider 可只在部分分类启用）。 */
  categories: Record<string, boolean>
  values: Record<string, string>
}

export interface AppSettings {
  providers: Record<string, ProviderValues>
}

const STORAGE_KEY = 'xindex-settings'

function sanitizeValues(raw: unknown): Record<string, string> {
  const values: Record<string, string> = {}
  if (raw && typeof raw === 'object') {
    for (const [key, value] of Object.entries(raw as Record<string, unknown>)) {
      if (typeof value === 'string') values[key] = value
    }
  }
  return values
}

interface LegacyProvider {
  id?: string
  enabled?: boolean
  endpoint?: string
  key?: string
  model?: string
  categories?: string[]
}

/** 兼容旧版存储结构：{translation:[…], metadata:{category:[…]}} → {providers:{id:{enabled,values}}}。 */
function migrateSettings(raw: unknown): AppSettings {
  const providers: Record<string, ProviderValues> = {}
  if (!raw || typeof raw !== 'object') return { providers }
  const parsed = raw as Record<string, unknown>

  // 新结构：直接读取（并做基本校验），不再迁移
  if (parsed.providers && typeof parsed.providers === 'object') {
    for (const [id, value] of Object.entries(parsed.providers as Record<string, unknown>)) {
      if (!value || typeof value !== 'object') continue
      const entry = value as Partial<ProviderValues>
      providers[id] = {
        enabled: entry.enabled === true,
        categories: sanitizeCategories(entry.categories),
        values: sanitizeValues(entry.values),
      }
    }
    return { providers }
  }

  // 旧结构：把 endpoint/key/model 映射进 values，启用状态按分类保留
  const merge = (
    entry: LegacyProvider,
    keys: Array<'endpoint' | 'key' | 'model'>,
    category?: string,
  ) => {
    const id = entry.id
    if (!id) return
    const target = providers[id] ?? { enabled: false, categories: {}, values: {} }
    if (category) {
      // 元数据：旧结构是「每分类一个开关」，逐分类保留
      target.categories[category] = target.categories[category] || entry.enabled === true
    } else {
      target.enabled = target.enabled || entry.enabled === true
    }
    for (const key of keys) {
      const value = entry[key]
      if (typeof value === 'string' && value && !target.values[key]) target.values[key] = value
    }
    providers[id] = target
  }

  if (Array.isArray(parsed.translation)) {
    for (const entry of parsed.translation as LegacyProvider[]) {
      merge(entry, ['endpoint', 'key', 'model'])
    }
  }
  const metadata = parsed.metadata
  if (Array.isArray(metadata)) {
    // 更旧的结构：一个源带 categories 数组，enabled 作用于列出的全部分类
    for (const entry of metadata as LegacyProvider[]) {
      for (const category of entry.categories ?? []) {
        merge(entry, ['endpoint', 'key'], category)
      }
    }
  } else if (metadata && typeof metadata === 'object') {
    for (const [category, list] of Object.entries(metadata as Record<string, unknown>)) {
      if (!Array.isArray(list)) continue
      for (const entry of list as LegacyProvider[]) {
        merge(entry, ['endpoint', 'key'], category)
      }
    }
  }
  return { providers }
}

function sanitizeCategories(raw: unknown): Record<string, boolean> {
  const categories: Record<string, boolean> = {}
  if (raw && typeof raw === 'object') {
    for (const [key, value] of Object.entries(raw as Record<string, unknown>)) {
      categories[key] = value === true
    }
  }
  return categories
}

/** 首次运行（尚无任何本地设置）时的默认启用项，保持开箱可用。 */
function seedSettings(): AppSettings {
  return {
    providers: {
      mymemory: { enabled: true, categories: {}, values: {} },
      bangumi: {
        enabled: false,
        categories: { novels: true, movies: true, shows: true },
        values: {},
      },
    },
  }
}

export function loadSettings(): AppSettings {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (!raw) return seedSettings()
    return migrateSettings(JSON.parse(raw))
  } catch {
    return seedSettings()
  }
}

export function saveSettings(settings: AppSettings): void {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(settings))
}

// ——— 注册表（GET /api/providers，模块级缓存） ———

let providersCache: RegisteredProvider[] | null = null
let providersRequest: Promise<RegisteredProvider[]> | null = null

/** 加载 provider 注册表；请求失败时抛错，由调用方呈现错误态。结果会被缓存，force=true 时强制刷新。 */
export function loadProviders(force = false): Promise<RegisteredProvider[]> {
  if (force) {
    providersCache = null
    providersRequest = null
  }
  if (providersCache) return Promise.resolve(providersCache)
  if (!providersRequest) {
    providersRequest = (async () => {
      let response: Response
      try {
        response = await fetch('/api/providers')
      } catch (error) {
        providersRequest = null
        throw new Error(
          `加载接口列表失败：${error instanceof Error ? error.message : String(error)}`,
        )
      }
      const payload = (await response.json().catch(() => null)) as {
        items?: RegisteredProvider[]
        error?: { message?: string }
      } | null
      if (!response.ok) {
        providersRequest = null
        throw new Error(payload?.error?.message ?? `加载接口列表失败：${response.status}`)
      }
      providersCache = Array.isArray(payload?.items) ? payload.items : []
      return providersCache
    })()
  }
  return providersRequest
}

/** 按 kind 过滤注册表（需先 await loadProviders）。 */
export function providersOfKind(kind: ProviderKind): RegisteredProvider[] {
  return providersCache?.filter((provider) => provider.kind === kind) ?? []
}

/** 按 id 查找注册表项（需先 await loadProviders）。 */
export function providerById(id: string): RegisteredProvider | undefined {
  return providersCache?.find((provider) => provider.id === id)
}

/** 当前启用的翻译 provider（翻译接口互斥，至多一个）。 */
export function enabledTranslationProvider(): RegisteredProvider | undefined {
  return providersOfKind('translate').find((provider) => isProviderEnabled(provider.id))
}

/** 指定分类下已启用的元数据 provider。 */
export function enabledMetadataProviders(category: MetadataCategoryId): RegisteredProvider[] {
  return providersOfKind('metadata').filter((provider) =>
    isMetadataProviderEnabled(provider.id, category),
  )
}

/** provider 是否已启用（翻译看 enabled；元数据看是否至少启用了一个分类）。 */
export function isProviderEnabled(id: string): boolean {
  const entry = loadSettings().providers[id]
  if (!entry) return false
  return entry.enabled === true || Object.values(entry.categories).some(Boolean)
}

/** 元数据 provider 在指定分类下是否启用。 */
export function isMetadataProviderEnabled(id: string, category: MetadataCategoryId): boolean {
  return loadSettings().providers[id]?.categories?.[category] === true
}

/** provider 的配置值；缺失的字段用注册表 descriptor 的 default 填充。 */
export function providerValues(id: string): Record<string, string> {
  const stored = loadSettings().providers[id]?.values ?? {}
  const values: Record<string, string> = {}
  for (const field of providerById(id)?.config ?? []) {
    values[field.key] = stored[field.key] ?? field.default ?? ''
  }
  // 保留注册表未声明但已存储的键（插件字段变化 / 旧数据）
  for (const [key, value] of Object.entries(stored)) {
    if (!(key in values)) values[key] = value
  }
  return values
}

export function setProviderValues(id: string, values: Record<string, string>): void {
  const settings = loadSettings()
  const entry = settings.providers[id] ?? { enabled: false, categories: {}, values: {} }
  entry.values = { ...entry.values, ...values }
  settings.providers[id] = entry
  saveSettings(settings)
}

/** 翻译接口互斥：仅启用指定 provider，其余翻译 provider 停用。 */
export function setTranslationProvider(id: string): void {
  const settings = loadSettings()
  for (const provider of providersOfKind('translate')) {
    const entry = settings.providers[provider.id] ?? { enabled: false, categories: {}, values: {} }
    entry.enabled = provider.id === id
    settings.providers[provider.id] = entry
  }
  saveSettings(settings)
}

/** 元数据 provider 在指定分类下的启用状态（同一 provider 可只启用部分分类）。 */
export function toggleMetadataProvider(
  id: string,
  category: MetadataCategoryId,
  enabled: boolean,
): void {
  const provider = providerById(id)
  if (provider && !(provider.categories ?? []).includes(category)) return
  const settings = loadSettings()
  const entry = settings.providers[id] ?? { enabled: false, categories: {}, values: {} }
  entry.categories = { ...entry.categories, [category]: enabled }
  settings.providers[id] = entry
  saveSettings(settings)
}

/** 调用后端翻译代理：默认取启用的翻译接口，也可指定 providerId 强制使用某个接口。 */
export async function translateText(
  text: string,
  targetLanguage: string,
  providerId?: string,
  sourceLanguage?: string,
): Promise<string> {
  const id = providerId ?? enabledTranslationProvider()?.id
  if (!id) throw new Error('尚未启用任何翻译接口，请先到「设置」中启用一个。')
  const values = providerValues(id)
  let response: Response
  try {
    response = await fetch('/api/translate', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({
        provider: id,
        text,
        target: targetLanguage,
        source: sourceLanguage?.trim() || undefined,
        endpoint: values.endpoint?.trim() || undefined,
        key: values.key?.trim() || undefined,
        model: values.model?.trim() || undefined,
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

/** searchMetadata 的 provider 参数：以 id 从注册表取配置值，endpoint/key 作为回退。 */
export interface MetadataProviderRef {
  id: string
  endpoint?: string
  key?: string
}

/** 调用后端元数据搜索代理：返回候选条目列表。keyword 与 id 至少提供其一。 */
export async function searchMetadata(
  source: string,
  keyword: string,
  provider: MetadataProviderRef,
  id?: string,
): Promise<MetadataCandidate[]> {
  const values = providerValues(provider.id)
  const endpoint = (values.endpoint ?? provider.endpoint ?? '').trim()
  const key = (values.key ?? provider.key ?? '').trim()
  let response: Response
  try {
    const query = new URLSearchParams({
      source,
      keyword,
    })
    if (id?.trim()) query.set('id', id.trim())
    if (endpoint) query.set('endpoint', endpoint)
    if (key) query.set('key', key)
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
