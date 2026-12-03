<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { reactive } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { Toaster, toast } from 'vue-sonner'
import {
  LuChevronRight,
  LuExternalLink,
  LuFileSearch,
  LuInbox,
  LuLoader2,
  LuPlus,
  LuRefreshCw,
  LuSearch,
  LuSettings,
  LuX,
} from 'vue-icons-plus/lu'

import { getStats, RESOURCE_APIS } from './api'
import {
  loadProviders,
  loadSettings,
  saveSettings,
  searchMetadata,
  setTranslationProvider,
  toggleMetadataProvider,
  translateText,
  type MetadataCandidate,
  type MetadataCategoryId,
  type ProviderField,
  type RegisteredProvider,
} from './settings'
import {
  ACCENT_NAMES,
  NEUTRAL_COLORS,
  allThemes,
  applyTheme,
  createCustomTheme,
  getTheme,
  initThemeSystem,
  loadCustomThemes,
  loadThemeState,
  saveCustomThemes,
  saveThemeState,
  type AccentName,
  type DisplayMode,
  type Flavor,
  type Theme,
  type ThemeColors,
} from './themes'
import ItemForm from './components/ItemForm.vue'
import SearchableSelect from './components/SearchableSelect.vue'
import PaginationControl from './components/PaginationControl.vue'
import { formatDuration } from './duration'
import {
  LANGUAGES,
  episodeTypeLabel,
  localizeLanguage,
  setLanguage,
  storedLanguage,
  t,
  type LanguageCode,
} from './i18n'
import { localizeTitle } from './i18n'
import { resourceLabelKey } from './i18n'
import type { MessageKey } from './i18n'
import type {
  Episode,
  ItemSummary,
  LibraryModel,
  Media,
  MovieCollection,
  Novel,
  NovelCollection,
  ResourceName,
  ShowCollection,
  Stats,
  Title,
  ResourceGroup,
} from './types'
import { RESOURCE_GROUPS, RESOURCES } from './types'

const ITEM_PAGE_SIZE = 20

const languageOptions = [...LANGUAGES]

const route = useRoute()
const router = useRouter()

function isResourceName(value: string): value is ResourceName {
  return value in RESOURCES
}

const resource = ref<ResourceName>('show')
const items = ref<ItemSummary[]>([])
const itemPage = ref(1)
const itemTotal = ref(0)
const selected = ref<LibraryModel | null>(null)
const members = ref<ItemSummary[]>([])
const stats = ref<Stats | null>(null)
const query = ref('')
const year = ref('')
const loadingList = ref(false)
const loadingDetail = ref(false)
const mutating = ref(false)
const editorOpen = ref(false)
const editorInitial = ref<LibraryModel>()
const editorResource = ref<ResourceName>(resource.value)
const editorDefaultShowId = ref<number>()
const showEpisodes = ref<ItemSummary[]>([])
const showEpisodesTotal = ref(0)
const showEpisodesLoading = ref(false)
const language = ref<LanguageCode>(storedLanguage())
let listGeneration = 0

watch(
  language,
  (nextLanguage) => {
    setLanguage(nextLanguage)
  },
  { immediate: true },
)

// 路由是唯一状态来源：URL 驱动 resource 与 selected，交互只改 URL。
let routeInitialized = false
watch(
  () => [String(route.params.resource ?? ''), route.params.id] as const,
  async ([name, rawId]) => {
    // 设置视图由模板单独渲染，不参与条目资源状态
    if (route.path === '/settings') return
    if (!isResourceName(name)) {
      // 初始导航未完成时 route 处于 START_LOCATION（空参数），等导航完成后 watch 会再次触发
      if (route.matched.length > 0) void router.replace('/show')
      return
    }
    const id = rawId != null ? Number(rawId) : null
    if (!routeInitialized || name !== resource.value) {
      routeInitialized = true
      resource.value = name
      itemPage.value = 1
      query.value = ''
      year.value = ''
      items.value = []
      itemTotal.value = 0
      selected.value = null
      showEpisodes.value = []
      showEpisodesTotal.value = 0
      showEpisodesLoading.value = false
      loadingDetail.value = false
      editorResource.value = name
      await Promise.all([refreshItems(), id != null ? loadDetail(id) : Promise.resolve()])
    } else if (id != null) {
      await loadDetail(id)
    } else {
      selected.value = null
    }
  },
  { immediate: true },
)

const definition = computed(() => RESOURCES[resource.value])
// 界面文案本地化：分类名 / 集合分组名（依赖 language 以便切语言时重算）
const definitionLabel = computed(() => {
  void language.value
  return t(resourceLabelKey(resource.value))
})
function groupLabel(group: ResourceGroup): string {
  return t(resourceLabelKey(group.primary))
}
const collectionMemberCount = computed(() =>
  selectedCollectionGroups.value.reduce((total, [, ids]) => total + ids.length, 0),
)
const collectionSwitchLabel = computed(() => {
  void language.value
  return activeResourceGroup.value.collection === 'novelCollection'
    ? t('collections')
    : t('series')
})
const groupLabelKey = computed<MessageKey>(() => {
  switch (resource.value) {
    case 'novelCollection':
      return 'volume'
    case 'movieCollection':
      return 'installment'
    default:
      return 'season'
  }
})
const activeResourceGroup = computed(
  () =>
    RESOURCE_GROUPS.find(
      (group) =>
        resource.value === group.primary ||
        resource.value === group.collection ||
        resource.value === group.episodes,
    ) ?? RESOURCE_GROUPS[0]!,
)

const selectedNovel = computed(() =>
  resource.value === 'novel' && selected.value ? (selected.value as Novel) : null,
)
const selectedMedia = computed(() =>
  (resource.value === 'movie' || resource.value === 'show') && selected.value
    ? (selected.value as Media)
    : null,
)
const selectedEpisode = computed(() =>
  resource.value === 'episode' && selected.value ? (selected.value as Episode) : null,
)
const selectedCollection = computed(() =>
  definition.value.collection && selected.value
    ? (selected.value as NovelCollection | MovieCollection | ShowCollection)
    : null,
)
const selectedCollectionGroups = computed(() => {
  if (!selectedCollection.value) return []
  let groups: Record<string, number[]>
  if (resource.value === 'novelCollection') {
    groups = (selectedCollection.value as NovelCollection).volumes
  } else if (resource.value === 'movieCollection') {
    groups = (selectedCollection.value as MovieCollection).installments
  } else {
    groups = (selectedCollection.value as ShowCollection).seasons
  }
  return Object.entries(groups).sort(([left], [right]) => Number(left) - Number(right))
})
const selectedName = computed(() => {
  return selected.value ? localizeText(selected.value.title) : ''
})
const selectedYear = computed(() => {
  if (!selected.value || definition.value.collection) return null
  return 'year' in selected.value ? (selected.value as Novel | Media).year : null
})
const selectedNsfw = computed(() => selected.value?.nsfw === true)
const availableYears = computed(() => {
  const years = Object.keys(stats.value?.by_year ?? {}).filter((value) => value !== 'unknown')
  return years.sort((left, right) => Number(right) - Number(left))
})
const yearOptions = computed(() => [
  { value: '', label: '全部年份' },
  { value: 'unknown', label: '年份未知' },
  ...availableYears.value.map((value) => ({ value, label: `${value} 年` })),
])
const activeResourceCount = computed(
  () => stats.value?.by_type[definition.value.statsKey] ?? itemTotal.value,
)
const unknownYearCount = computed(() => stats.value?.by_year.unknown ?? 0)
const itemTotalPages = computed(() => Math.max(1, Math.ceil(itemTotal.value / ITEM_PAGE_SIZE)))
const pagedItems = computed(() => items.value)

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : t('unknownError')
}
/** 按用户选择语言取文本；无对应翻译时回退原始内容。 */
function localizeText(localized: Title | null | undefined): string {
  return localizeTitle(localized, language.value)
}

// 单集详情的「所属 Show」：显示「本地化标题 [ID]」，标题读取失败时只显示 [ID]
const episodeShowTitles = ref<Record<number, Title>>({})

async function loadEpisodeShowTitle(showId: number) {
  if (episodeShowTitles.value[showId]) return
  try {
    const show = (await RESOURCE_APIS.show.get(showId)) as Media
    episodeShowTitles.value = { ...episodeShowTitles.value, [showId]: show.title }
  } catch {
    // 标题仅用于展示，读取失败时保留 [ID]
  }
}

watch(
  () => selectedEpisode.value?.show_id,
  (showId) => {
    if (showId) void loadEpisodeShowTitle(showId)
  },
  { immediate: true },
)

function showLabel(showId: number): string {
  const title = episodeShowTitles.value[showId]
  const name = title ? localizeText(title) : ''
  return name ? `${name} [${showId}]` : `[${showId}]`
}
// 设置页：翻译接口 / 元数据获取 / 主题设置 / 语言
const SETTINGS_TABS = [
  { id: 'translation', labelKey: 'settingsTabsTranslation' },
  { id: 'metadata', labelKey: 'settingsTabsMetadata' },
  { id: 'theme', labelKey: 'settingsTabsTheme' },
  { id: 'language', labelKey: 'settingsTabsLanguage' },
] as const
type SettingsTabId = (typeof SETTINGS_TABS)[number]['id']
const METADATA_CATEGORIES = [
  { id: 'novels', labelKey: 'novels' },
  { id: 'movies', labelKey: 'movies' },
  { id: 'shows', labelKey: 'shows' },
] as const
const settingsTab = ref<SettingsTabId>('translation')
watch(settingsTab, () => {
  metadataResults.value = []
  expandedProvider.value = ''
})
const settingsTabIndex = computed(() =>
  Math.max(0, SETTINGS_TABS.findIndex((tab) => tab.id === settingsTab.value)),
)
const expandedProvider = ref('')
function categoryKey(categoryId: string, providerId: string): string {
  return `${categoryId}/${providerId}`
}
const customThemeFlavor = ref<Flavor>('mocha')
const lightThemes = computed(() => themeList.value.filter((theme) => theme.mode === 'light'))
const darkThemes = computed(() => themeList.value.filter((theme) => theme.mode === 'dark'))
const customThemeFlavors = computed<Flavor[]>(() =>
  customThemeMode.value === 'light' ? ['latte'] : ['frappe', 'macchiato', 'mocha'],
)
const settingsForm = reactive(loadSettings())
// 注册表（GET /api/providers）：翻译 / 元数据列表与配置字段完全由它驱动
const registeredProviders = ref<RegisteredProvider[]>([])
const providersLoading = ref(false)
const providersError = ref('')
const translationProviders = computed(() =>
  registeredProviders.value.filter((provider) => provider.kind === 'translate'),
)
const metadataProvidersByCategory = computed(() => {
  const grouped = {} as Record<MetadataCategoryId, RegisteredProvider[]>
  for (const category of METADATA_CATEGORIES) {
    grouped[category.id] = registeredProviders.value.filter(
      (provider) =>
        provider.kind === 'metadata' && (provider.categories ?? []).includes(category.id),
    )
  }
  return grouped
})
function isProviderEnabled(id: string): boolean {
  return settingsForm.providers[id]?.enabled === true
}
/** 元数据 provider 在指定分类下是否启用（旧 UI 的「每分类开关」语义）。 */
function isMetadataProviderEnabled(id: string, category: MetadataCategoryId): boolean {
  return settingsForm.providers[id]?.categories?.[category] === true
}
/** 保证每个注册表 provider 在表单中有可绑定的条目，缺省值取自 config[].default。 */
function ensureProviderEntries() {
  for (const provider of registeredProviders.value) {
    let entry = settingsForm.providers[provider.id]
    if (!entry) {
      entry = { enabled: false, categories: {}, values: {} }
      settingsForm.providers[provider.id] = entry
    }
    for (const field of provider.config ?? []) {
      if (entry.values[field.key] === undefined) entry.values[field.key] = field.default ?? ''
    }
  }
}
/** 保存当前编辑，再从存储重新载入，供存储写操作后同步界面。 */
function refreshSettingsForm() {
  settingsForm.providers = loadSettings().providers
  ensureProviderEntries()
}
async function loadProviderRegistry() {
  providersLoading.value = true
  providersError.value = ''
  try {
    registeredProviders.value = await loadProviders()
    ensureProviderEntries()
  } catch (error) {
    providersError.value = errorMessage(error)
  } finally {
    providersLoading.value = false
  }
}
function enableOnlyTranslation(id: string) {
  saveSettings({ ...settingsForm })
  setTranslationProvider(id)
  refreshSettingsForm()
}
function setMetadataProviderEnabled(
  categoryId: MetadataCategoryId,
  providerId: string,
  enabled: boolean,
) {
  saveSettings({ ...settingsForm })
  toggleMetadataProvider(providerId, categoryId, enabled)
  refreshSettingsForm()
}
/** 配置字段文案：endpoint/key/model 沿用既有 i18n，其余用注册表 label。 */
function providerFieldLabel(field: ProviderField, metadata = false): string {
  if (field.key === 'endpoint') return t('settingsEndpoint')
  if (field.key === 'key') return metadata ? t('settingsApiKeyOptional') : t('settingsApiKey')
  if (field.key === 'model') return t('settingsModel')
  return field.label ?? field.key
}
/** 供模板 v-model 绑定的可赋值配置对象（条目已在注册表加载时初始化）。 */
function providerConfigValues(provider: RegisteredProvider): Record<string, string> {
  return settingsForm.providers[provider.id]?.values ?? {}
}
const savingSettings = ref(false)
const testingTranslationId = ref('')
const searchingMetadata = ref(false)
const metadataKeyword = ref('')
const metadataResults = ref<MetadataCandidate[]>([])
const isSettingsView = computed(() => route.path === '/settings')

// 主题系统状态（themes.ts 为单一事实来源，refs 仅用于界面同步）
const displayMode = ref<DisplayMode>(loadThemeState().displayMode)
const selectedThemeId = ref(loadThemeState().selectedThemeId)
const selectedAccentIndex = ref(loadThemeState().accentIndex)
const customThemes = ref<Theme[]>(loadCustomThemes())
const themeList = computed(() => allThemes(customThemes.value))
const customThemeName = ref('')
const customThemeMode = ref<'light' | 'dark'>('dark')
watch(customThemeMode, (mode) => {
  const allowed: Flavor[] = mode === 'light' ? ['latte'] : ['frappe', 'macchiato', 'mocha']
  if (!allowed.includes(customThemeFlavor.value)) customThemeFlavor.value = allowed[0]!
})
const customThemeAccents = ref<string[]>([])
const customAccentInput = ref('')
const customThemeColors = reactive<ThemeColors>({})

function themeAccentHex(theme: Theme, accent: string): string {
  if (ACCENT_NAMES.includes(accent as AccentName)) {
    const value = getComputedStyle(document.documentElement)
      .getPropertyValue(`--ctp-${theme.flavor}-${accent}`)
      .trim()
    return value || '#cccccc'
  }
  return accent
}

function flavorLabel(flavor: Flavor): string {
  return { latte: 'Latte', frappe: 'Frappé', macchiato: 'Macchiato', mocha: 'Mocha' }[flavor]
}

function setDisplayMode(mode: DisplayMode) {
  displayMode.value = mode
  const state = loadThemeState()
  state.displayMode = mode
  saveThemeState(state)
  applyTheme()
}

function selectTheme(id: string) {
  selectedThemeId.value = id
  selectedAccentIndex.value = 0
  const state = loadThemeState()
  state.selectedThemeId = id
  state.accentIndex = 0
  // 选中主题时同步显示模式为主题的模式，顶栏可再手动切换
  state.displayMode = getTheme(id).mode
  saveThemeState(state)
  displayMode.value = state.displayMode
  applyTheme()
}

function selectAccent(index: number) {
  selectedAccentIndex.value = index
  const state = loadThemeState()
  state.accentIndex = index
  saveThemeState(state)
  applyTheme()
}

/** 点击某个主题的强调色：同时切换主题与该强调色。 */
function selectThemeAccent(themeId: string, index: number) {
  selectedThemeId.value = themeId
  selectedAccentIndex.value = index
  const state = loadThemeState()
  state.selectedThemeId = themeId
  state.accentIndex = index
  state.displayMode = getTheme(themeId).mode
  saveThemeState(state)
  displayMode.value = state.displayMode
  applyTheme()
}

function deleteCustomTheme(id: string) {
  const themes = loadCustomThemes().filter((theme) => theme.id !== id)
  saveCustomThemes(themes)
  customThemes.value = themes
  const state = loadThemeState()
  if (state.selectedThemeId === id) {
    state.selectedThemeId = 'mocha'
    state.accentIndex = 0
    saveThemeState(state)
  }
  applyTheme()
}

function addCustomAccent() {
  const hex = customAccentInput.value.trim()
  if (/^#[0-9a-fA-F]{6}$/.test(hex) && !customThemeAccents.value.includes(hex)) {
    customThemeAccents.value.push(hex)
    customAccentInput.value = ''
  }
}

function createThemeNow() {
  const theme = createCustomTheme(
    customThemeName.value,
    customThemeMode.value,
    customThemeFlavor.value,
    customThemeAccents.value,
    { ...customThemeColors },
  )
  const themes = [...loadCustomThemes(), theme]
  saveCustomThemes(themes)
  customThemes.value = themes
  customThemeName.value = ''
  customThemeAccents.value = []
  customAccentInput.value = ''
  for (const color of NEUTRAL_COLORS) customThemeColors[color] = undefined
  selectTheme(theme.id)
}

function saveSettingsNow() {
  savingSettings.value = true
  try {
    saveSettings({ ...settingsForm })
    notify('success', t('settingsSaved'))
  } finally {
    savingSettings.value = false
  }
}

async function testTranslationNow(providerId: string) {
	saveSettings({ ...settingsForm })
	testingTranslationId.value = providerId
	try {
		const out = await translateText('你好，世界。', 'en', providerId, 'zh-Hans')
		notify('success', t('translateSuccess', { text: out }))
	} catch (error) {
		notify('error', errorMessage(error))
	} finally {
		testingTranslationId.value = ''
	}
}

async function testMetadataNow(categoryId: MetadataCategoryId, providerId: string) {
	const provider = metadataProvidersByCategory.value[categoryId].find(
		(entry) => entry.id === providerId,
	)
	if (!provider) return
	if (!metadataKeyword.value.trim()) {
		notify('warning', t('settingsKeyword') + '？')
		return
	}
	saveSettings({ ...settingsForm })
	searchingMetadata.value = true
	metadataResults.value = []
	try {
		metadataResults.value = await searchMetadata(
			provider.id,
			metadataKeyword.value.trim(),
			provider,
		)
		if (!metadataResults.value.length) notify('warning', t('settingsNoResult'))
	} catch (error) {
		notify('error', errorMessage(error))
	} finally {
		searchingMetadata.value = false
	}
}

function notify(tone: 'success' | 'warning' | 'error', text: string) {
	toast[tone](text)
}

async function refreshStats() {
  try {
    stats.value = await getStats()
  } catch (error) {
    notify('error', t('statsFailed', { message: errorMessage(error) }))
  }
}

async function reloadItems() {
  try {
    await Promise.all([refreshStats(), refreshItems()])
  } catch (error) {
    notify('error', t('refreshFailed', { message: errorMessage(error) }))
  }
}

async function loadDetail(id: number) {
  const currentResource = resource.value
  loadingDetail.value = true
  try {
    const record = await RESOURCE_APIS[currentResource].get(id)
    if (resource.value !== currentResource) return
    selected.value = record
    if (currentResource === 'show') {
      await loadShowEpisodes(id)
    } else {
      showEpisodes.value = []
      showEpisodesTotal.value = 0
      showEpisodesLoading.value = false
    }
  } catch (error) {
    if (resource.value === currentResource) {
      selected.value = null
      notify('error', `无法读取条目：${errorMessage(error)}`)
    }
  } finally {
    if (resource.value === currentResource) loadingDetail.value = false
  }
}

async function refreshItems() {
  const generation = ++listGeneration
  const currentResource = resource.value
  loadingList.value = true
  try {
    const result = await RESOURCE_APIS[currentResource].list({
      q: query.value.trim() || undefined,
      year: definition.value.collection ? undefined : year.value || undefined,
      page: itemPage.value,
      pageSize: ITEM_PAGE_SIZE,
    })
    if (generation !== listGeneration || resource.value !== currentResource) return
    items.value = result.items
    itemTotal.value = result.total
    itemPage.value = result.page
  } catch (error) {
    if (generation === listGeneration) {
      items.value = []
      itemTotal.value = 0
      selected.value = null
      notify('error', t('loadFailed', { name: definitionLabel.value, message: errorMessage(error) }))
    }
  } finally {
    if (generation === listGeneration) loadingList.value = false
  }
}

async function applyItemFilters() {
  itemPage.value = 1
  await refreshItems()
}

async function goToItemPage(page: number) {
  itemPage.value = Math.min(Math.max(page, 1), itemTotalPages.value)
  await refreshItems()
}

function selectResource(name: ResourceName) {
  void router.push(`/${name}`)
}

function selectItem(item: ItemSummary) {
  void router.push(`/${resource.value}/${item.id}`)
}
// 详情内可拖拽排序的数组（标签 / 元数据来源 / 下载）
const dragActive = ref<null | 'tags' | 'sources' | 'downloads'>(null)
const dragIndex = ref(-1)

function onSortDragStart(list: 'tags' | 'sources' | 'downloads', index: number) {
  dragActive.value = list
  dragIndex.value = index
}

function onSortDragEnd() {
  dragActive.value = null
  dragIndex.value = -1
}

async function onSortDrop(targetIndex: number) {
  const list = dragActive.value
  const from = dragIndex.value
  dragActive.value = null
  dragIndex.value = -1
  if (list == null || from < 0 || !selected.value || from === targetIndex) return
  const media = selectedMedia.value
  const episode = selectedEpisode.value
  let patch: Record<string, unknown> | null = null
  if (list === 'tags' && media) {
    const tags = [...media.tags]
    const [moved] = tags.splice(from, 1)
    if (moved === undefined) return
    tags.splice(targetIndex, 0, moved)
    patch = { tags }
  } else if (list === 'sources' && media) {
    const sources = [...media.metadata_sources]
    const [moved] = sources.splice(from, 1)
    if (moved === undefined) return
    sources.splice(targetIndex, 0, moved)
    patch = { metadata_sources: sources }
  } else if (list === 'downloads') {
    const downloads = [...(media?.downloads ?? episode?.downloads ?? [])]
    const [moved] = downloads.splice(from, 1)
    if (moved === undefined) return
    downloads.splice(targetIndex, 0, moved)
    patch = { downloads }
  }
  if (!patch) return
  mutating.value = true
  try {
    const { id: _ignored, ...payload } = selected.value
    const result = await RESOURCE_APIS[resource.value].update(selected.value.id, {
      ...payload,
      ...patch,
    })
    selected.value = result
    notify('success', t('orderSaved'))
  } catch (error) {
    await loadDetail(selected.value.id)
    notify('error', t('orderSaveFailed', { message: errorMessage(error) }))
  } finally {
    mutating.value = false
  }
}

async function openEditor(initial?: LibraryModel, forResource: ResourceName = resource.value) {
  editorResource.value = forResource
  editorInitial.value = initial
  members.value = []
  const memberResource = RESOURCES[forResource].memberResource
  if (memberResource) {
    try {
      members.value = (await RESOURCE_APIS[memberResource].list({ pageSize: 100 })).items
    } catch (error) {
      notify('error', `无法读取集合成员：${errorMessage(error)}`)
      return
    }
  }
  editorOpen.value = true
}

async function openEpisodeEditor() {
  if (resource.value !== 'show' || !selected.value) return
  editorDefaultShowId.value = selected.value.id
  await openEditor(undefined, 'episode')
}

function viewEpisode(summary: ItemSummary) {
  void router.push(`/episode/${summary.id}`)
}

async function loadShowEpisodes(showId: number) {
  showEpisodesLoading.value = true
  try {
    const result = await RESOURCE_APIS.episode.list({ showId, pageSize: 100 })
    if (resource.value !== 'show' || selected.value?.id !== showId) return
    showEpisodes.value = result.items
    showEpisodesTotal.value = result.total
  } catch (error) {
    if (resource.value === 'show' && selected.value?.id === showId) {
      showEpisodes.value = []
      showEpisodesTotal.value = 0
      notify('error', t('episodeLoadFailed', { message: errorMessage(error) }))
    }
  } finally {
    showEpisodesLoading.value = false
  }
}

async function deleteEpisode(episode: ItemSummary) {
  if (!window.confirm(t('episodeDeleteConfirm', { name: localizeText(episode.title), id: episode.id }))) return
  const showId = selected.value?.id
  mutating.value = true
  try {
    await RESOURCE_APIS.episode.delete(episode.id)
    await refreshStats()
    if (showId && resource.value === 'show') await loadShowEpisodes(showId)
    notify('success', t('episodeDeleted'))
  } catch (error) {
    notify('error', t('deleteFailed', { message: errorMessage(error) }))
  } finally {
    mutating.value = false
  }
}

function closeEditor() {
  editorOpen.value = false
  editorDefaultShowId.value = undefined
}

async function saveItem(payload: unknown) {
  mutating.value = true
  const savedResource = editorResource.value
  try {
    const api = RESOURCE_APIS[savedResource]
    const result = editorInitial.value
      ? await api.update(editorInitial.value.id, payload)
      : await api.create(payload)
    editorOpen.value = false
    editorInitial.value = undefined
    editorDefaultShowId.value = undefined
    editorResource.value = resource.value
    await refreshStats()
    if (savedResource === resource.value) {
      // 新增/编辑当前分类条目：导航到该条目标
      const target = `/${savedResource}/${result.id}`
      if (route.fullPath === target) {
        await loadDetail(result.id)
      } else {
        await router.push(target)
      }
      await refreshItems()
    } else if (savedResource === 'episode' && resource.value === 'show') {
      // 从 Show 详情添加单集：留在当前页刷新单集
      await refreshItems()
      const showId = Number(route.params.id)
      if (Number.isFinite(showId)) await loadShowEpisodes(showId)
    }
    notify('success', t('saved', { name: t(resourceLabelKey(savedResource)) }))
  } catch (error) {
    notify('error', t('saveFailed', { message: errorMessage(error) }))
  } finally {
    mutating.value = false
  }
}

async function deleteSelected() {
  if (!selected.value) return
  const id = selected.value.id
  if (!window.confirm(`t('itemDeleteConfirm', { name: selectedName.value, id })`)) return
  mutating.value = true
  try {
    await RESOURCE_APIS[resource.value].delete(id)
    selected.value = null
    await Promise.all([refreshItems(), refreshStats()])
    await router.push(`/${resource.value}`)
    notify('success', t('itemDeleted'))
  } catch (error) {
    notify('error', t('deleteFailed', { message: errorMessage(error) }))
  } finally {
    mutating.value = false
  }
}

function memberName(id: number): string {
  const member = members.value.find((item) => item.id === id)
  return member ? localizeText(member.title) : String(id)
}

onMounted(() => {
  void initThemeSystem()
  void refreshStats()
  void loadProviderRegistry()
})
</script>

<template>
  <div class="app-shell">
    <aside class="sidebar">
      <div class="brand">
        <span class="brand__mark tone-accent">源</span>
        <div class="brand__copy">
          <strong>XIndex</strong>
        </div>
      </div>

      <nav class="resource-nav" aria-label="资料类型">
        <p class="resource-nav__title">{{ t('navCategory') }}</p>
        <button
          v-for="group in RESOURCE_GROUPS"
          :key="group.primary"
          class="resource-nav__item tone-accent"
          :class="{
            'is-active':
              resource === group.primary ||
              resource === group.collection ||
              resource === group.episodes,
          }"
          type="button"
          @click="selectResource(group.primary)"
        >
          <span class="resource-nav__dot" aria-hidden="true" />
          <span class="resource-nav__label">{{ groupLabel(group) }}</span>
          <span class="resource-nav__count">{{
            stats?.by_type[RESOURCES[group.primary].statsKey] ?? 0
          }}</span>
        </button>
      </nav>

      <footer class="sidebar-footer">
        <button
          class="sidebar-footer__entry"
          type="button"
          @click="router.push('/show')"
        >
          <span>{{ t('allItems') }}</span>
          <strong>{{ stats?.total ?? '—' }}</strong>
        </button>
        <button
          class="sidebar-footer__entry"
          type="button"
          :class="{ 'is-active': isSettingsView }"
          @click="router.push('/settings')"
        >
          <LuSettings aria-hidden="true" />
          <span>{{ t('settings') }}</span>
        </button>
      </footer>
    </aside>

    <main class="workspace">
      <header v-if="!isSettingsView" class="topbar">
        <div>
          <p class="breadcrumb">{{ t('library') }} / {{ definitionLabel }}</p>
          <h1>{{ definitionLabel }}</h1>
        </div>
        <div class="topbar-actions">
          <div class="mode-switch" role="group" :aria-label="t('themeMode')">
            <button
              type="button"
              :class="{ active: displayMode === 'light' }"
              @click="setDisplayMode('light')"
            >
              {{ t('displayLight') }}
            </button>
            <button
              type="button"
              :class="{ active: displayMode === 'dark' }"
              @click="setDisplayMode('dark')"
            >
              {{ t('displayDark') }}
            </button>
            <button
              type="button"
              :class="{ active: displayMode === 'system' }"
              @click="setDisplayMode('system')"
            >
              {{ t('displaySystem') }}
            </button>
          </div>
          <button
            v-if="!isSettingsView"
            class="primary-action tone-accent"
            type="button"
            @click="openEditor()"
          >
            <LuPlus class="primary-action__icon" aria-hidden="true" />
            {{ t('addNew', { name: definitionLabel }) }}
          </button>
        </div>
      </header>

      <template v-if="isSettingsView">
        <div
          class="settings-tabs"
          role="tablist"
          aria-label="设置分类"
          :data-tab="settingsTabIndex"
        >
          <button
            v-for="tab in SETTINGS_TABS"
            :key="tab.id"
            type="button"
            role="tab"
            :aria-selected="settingsTab === tab.id"
            :class="{ active: settingsTab === tab.id }"
            @click="settingsTab = tab.id"
          >
            {{ t(tab.labelKey) }}
          </button>
        </div>
        <section class="settings-panel" aria-label="设置内容">
          <div v-if="settingsTab === 'translation'" class="settings-section">
            <h3>{{ t('settingsTabsTranslation') }}</h3>
            <p class="settings-hint">{{ t('settingsTranslateHint') }}</p>
            <p class="settings-note">{{ t('translationSingle') }}</p>
            <p v-if="providersLoading" class="settings-state">{{ t('settingsProvidersLoading') }}</p>
            <div v-else-if="providersError" class="settings-state settings-state--error">
              <span>{{ t('settingsProvidersFailed', { message: providersError }) }}</span>
              <button class="settings-action" type="button" @click="loadProviderRegistry">
                {{ t('retry') }}
              </button>
            </div>
            <p v-else-if="!translationProviders.length" class="settings-no-config">
              {{ t('settingsNoProviders') }}
            </p>
            <div v-else class="provider-list">
              <article
                v-for="provider in translationProviders"
                :key="provider.id"
                class="provider-row"
                :class="{
                  'is-expanded': expandedProvider === provider.id,
                  'is-enabled': isProviderEnabled(provider.id),
                }"
                :title="t('expandHint')"
                @click="expandedProvider = expandedProvider === provider.id ? '' : provider.id"
              >
                <label class="switch-toggle" @click.stop>
                  <input
                    type="radio"
                    name="translation-provider"
                    :checked="isProviderEnabled(provider.id)"
                    @change="enableOnlyTranslation(provider.id)"
                  />
                  <span class="switch-toggle__track" aria-hidden="true" />
                </label>
                <strong class="provider-row__name">{{ provider.name }}</strong>
                <span v-if="isProviderEnabled(provider.id)" class="provider-status">{{
                  t('settingsEnabled')
                }}</span>
                <div class="provider-actions" @click.stop>
                  <button
                    class="settings-action"
                    type="button"
                    :disabled="testingTranslationId === provider.id"
                    @click="testTranslationNow(provider.id)"
                  >
                    {{ testingTranslationId === provider.id ? t('translating') : t('test') }}
                  </button>
                  <button
                    class="settings-action"
                    type="button"
                    :disabled="savingSettings"
                    @click="saveSettingsNow"
                  >
                    {{ t('save') }}
                  </button>
                </div>
                <div v-if="expandedProvider === provider.id" class="provider-config" @click.stop>
                  <p v-if="!(provider.config?.length)" class="settings-no-config">
                    {{ t('settingsNoConfig') }}
                  </p>
                  <label
                    v-for="field in provider.config ?? []"
                    :key="field.key"
                    class="settings-field"
                  >
                    <span>{{ providerFieldLabel(field) }}</span>
                    <input
                      v-model="providerConfigValues(provider)[field.key]"
                      :type="field.type === 'password' ? 'password' : 'text'"
                      :autocomplete="field.type === 'password' ? 'off' : 'on'"
                      :placeholder="field.default ?? ''"
                    />
                  </label>
                </div>
              </article>
            </div>          </div>
          <div v-else-if="settingsTab === 'metadata'" class="settings-section">
            <h3>{{ t('settingsTabsMetadata') }}</h3>
            <p class="settings-hint">{{ t('settingsMetadataHint') }}</p>
            <p v-if="providersLoading" class="settings-state">{{ t('settingsProvidersLoading') }}</p>
            <div v-else-if="providersError" class="settings-state settings-state--error">
              <span>{{ t('settingsProvidersFailed', { message: providersError }) }}</span>
              <button class="settings-action" type="button" @click="loadProviderRegistry">
                {{ t('retry') }}
              </button>
            </div>
            <template v-else>
              <div
                v-for="category in METADATA_CATEGORIES"
                :key="category.id"
                class="metadata-category"
              >
                <h4>{{ t(category.labelKey) }}</h4>
                <p
                  v-if="!metadataProvidersByCategory[category.id].length"
                  class="settings-no-config"
                >
                  {{ t('settingsNoProviders') }}
                </p>
                <div v-else class="provider-list">
                  <article
                    v-for="provider in metadataProvidersByCategory[category.id]"
                    :key="provider.id"
                    class="provider-row"
                    :class="{
                      'is-expanded': expandedProvider === categoryKey(category.id, provider.id),
                      'is-enabled': isMetadataProviderEnabled(provider.id, category.id),
                    }"
                    :title="t('expandHint')"
                    @click="expandedProvider = expandedProvider === categoryKey(category.id, provider.id) ? '' : categoryKey(category.id, provider.id)"
                  >
                    <label class="switch-toggle" @click.stop>
                      <input
                        type="checkbox"
                        :checked="isMetadataProviderEnabled(provider.id, category.id)"
                        @change="setMetadataProviderEnabled(category.id, provider.id, !isMetadataProviderEnabled(provider.id, category.id))"
                      />
                      <span class="switch-toggle__track" aria-hidden="true" />
                    </label>
                    <strong class="provider-row__name">{{ provider.name }}</strong>
                    <span
                      v-if="isMetadataProviderEnabled(provider.id, category.id)"
                      class="provider-status"
                      >{{ t('settingsEnabled') }}</span
                    >
                    <div class="provider-actions" @click.stop>
                      <button
                        class="settings-action"
                        type="button"
                        :disabled="searchingMetadata"
                        @click="testMetadataNow(category.id, provider.id)"
                      >
                        {{ searchingMetadata ? t('settingsSearching') : t('test') }}
                      </button>
                      <button
                        class="settings-action"
                        type="button"
                        :disabled="savingSettings"
                        @click="saveSettingsNow"
                      >
                        {{ t('save') }}
                      </button>
                    </div>
                    <div
                      v-if="expandedProvider === categoryKey(category.id, provider.id)"
                      class="provider-config"
                      @click.stop
                    >
                      <p v-if="!(provider.config?.length)" class="settings-no-config">
                        {{ t('settingsNoConfig') }}
                      </p>
                      <label
                        v-for="field in provider.config ?? []"
                        :key="field.key"
                        class="settings-field"
                      >
                        <span>{{ providerFieldLabel(field, true) }}</span>
                        <input
                          v-model="providerConfigValues(provider)[field.key]"
                          :type="field.type === 'password' ? 'password' : 'text'"
                          :autocomplete="field.type === 'password' ? 'off' : 'on'"
                          :placeholder="field.default ?? ''"
                        />
                      </label>
                      <div class="metadata-search">
                        <input v-model="metadataKeyword" :placeholder="t('settingsKeyword')" @keydown.enter.prevent="testMetadataNow(category.id, provider.id)" />
                      </div>
                      <div v-if="metadataResults.length" class="metadata-results">
                        <div v-for="item in metadataResults" :key="item.source_id" class="metadata-result">
                          <img v-if="item.image" :src="item.image" alt="" />
                          <div>
                            <strong>{{ item.title_cn || item.title }}</strong>
                            <small>{{ item.date ?? '' }}</small>
                          </div>
                        </div>
                      </div>
                    </div>
                  </article>
                </div>
              </div>            </template>          </div>
          <div v-else-if="settingsTab === 'theme'" class="settings-section">
            <h3>{{ t('settingsTabsTheme') }}</h3>
            <div class="mode-switch settings-mode" role="group" :aria-label="t('themeMode')">
              <button
                type="button"
                :class="{ active: displayMode === 'light' }"
                @click="setDisplayMode('light')"
              >
                {{ t('displayLight') }}
              </button>
              <button
                type="button"
                :class="{ active: displayMode === 'dark' }"
                @click="setDisplayMode('dark')"
              >
                {{ t('displayDark') }}
              </button>
              <button
                type="button"
                :class="{ active: displayMode === 'system' }"
                @click="setDisplayMode('system')"
              >
                {{ t('displaySystem') }}
              </button>
            </div>
            <p class="settings-hint">{{ t('settingsThemeHint') }}</p>
            <div class="theme-group">
              <h4>{{ t('displayLight') }}</h4>
              <div class="theme-grid">
              <article
                v-for="theme in lightThemes"
                :key="theme.id"
                class="theme-card"
                :class="{ 'is-active': selectedThemeId === theme.id }"
                @click="selectTheme(theme.id)"
              >
                <header>
                  <strong>{{ theme.name }}</strong>
                  <span class="theme-mode-badge">{{
                    theme.mode === 'light' ? t('displayLight') : t('displayDark')
                  }}</span>
                  <button
                    v-if="theme.custom"
                    class="danger-icon"
                    type="button"
                    :aria-label="t('themeDelete')"
                    @click.stop="deleteCustomTheme(theme.id)"
                  >
                    <LuX aria-hidden="true" />
                  </button>
                </header>
                <div class="theme-accents">
                  <button
                    v-for="(accent, index) in theme.accents"
                    :key="index"
                    class="accent-dot"
                    type="button"
                    :class="{
                      'is-active': selectedThemeId === theme.id && selectedAccentIndex === index,
                    }"
                    :style="{ background: themeAccentHex(theme, accent) }"
                    :title="String(accent)"
                    @click.stop="selectThemeAccent(theme.id, index)"
                  />
                </div>
              </article>
              </div>
            </div>
            <div class="theme-group">
              <h4>{{ t('displayDark') }}</h4>
              <div class="theme-grid">
              <article
                v-for="theme in darkThemes"
                :key="theme.id"
                class="theme-card"
                :class="{ 'is-active': selectedThemeId === theme.id }"
                @click="selectTheme(theme.id)"
              >
                <header>
                  <strong>{{ theme.name }}</strong>
                  <span class="theme-mode-badge">{{
                    theme.mode === 'light' ? t('displayLight') : t('displayDark')
                  }}</span>
                  <button
                    v-if="theme.custom"
                    class="danger-icon"
                    type="button"
                    :aria-label="t('themeDelete')"
                    @click.stop="deleteCustomTheme(theme.id)"
                  >
                    <LuX aria-hidden="true" />
                  </button>
                </header>
                <div class="theme-accents">
                  <button
                    v-for="(accent, index) in theme.accents"
                    :key="index"
                    class="accent-dot"
                    type="button"
                    :class="{
                      'is-active': selectedThemeId === theme.id && selectedAccentIndex === index,
                    }"
                    :style="{ background: themeAccentHex(theme, accent) }"
                    :title="String(accent)"
                    @click.stop="selectThemeAccent(theme.id, index)"
                  />
                </div>
              </article>
              </div>
            </div>
            <div class="theme-form">
              <h4>{{ t('themeAdd') }}</h4>
              <p class="settings-hint">{{ t('themeCustomHint') }}</p>
              <label class="settings-field">
                <span>{{ t('themeName') }}</span>
                <input v-model="customThemeName" :placeholder="t('customThemeDefault')" />
              </label>
              <div class="theme-form__mode">
                <span>{{ t('themeMode') }}</span>
                <div class="mode-switch">
                  <button
                    type="button"
                    :class="{ active: customThemeMode === 'light' }"
                    @click="customThemeMode = 'light'"
                  >
                    {{ t('displayLight') }}
                  </button>
                  <button
                    type="button"
                    :class="{ active: customThemeMode === 'dark' }"
                    @click="customThemeMode = 'dark'"
                  >
                    {{ t('displayDark') }}
                  </button>
                </div>
              </div>
              <div class="theme-form__mode">
                <span>{{ t('themeBase') }}</span>
                <div class="mode-switch">
                  <button
                    v-for="flavor in customThemeFlavors"
                    :key="flavor"
                    type="button"
                    :class="{ active: customThemeFlavor === flavor }"
                    @click="customThemeFlavor = flavor"
                  >
                    {{ flavorLabel(flavor) }}
                  </button>
                </div>
              </div>
              <label class="settings-field">
                <span>{{ t('accentHex') }}</span>
                <input
                  v-model="customAccentInput"
                  placeholder="#cba6f7"
                  @keydown.enter.prevent="addCustomAccent"
                />
              </label>
              <div class="theme-form__accents">
                <button
                  v-for="hex in customThemeAccents"
                  :key="hex"
                  class="accent-dot is-active"
                  type="button"
                  :style="{ background: hex }"
                  :title="hex"
                  @click="customThemeAccents = customThemeAccents.filter((value) => value !== hex)"
                />
              </div>
              <h4 class="theme-form__sub">{{ t('themeColors') }}</h4>
              <p class="settings-hint">{{ t('themeColorsHint') }}</p>
              <div class="theme-colors">
                <label
                  v-for="color in NEUTRAL_COLORS"
                  :key="color"
                  class="theme-color-field"
                >
                  <span>{{ color }}</span>
                  <input
                    v-model="customThemeColors[color]"
                    type="text"
                    placeholder="—"
                    :style="customThemeColors[color] ? { borderColor: customThemeColors[color] } : {}"
                  />
                </label>
              </div>
              <div class="settings-actions">
                <button class="primary-action tone-accent" type="button" @click="createThemeNow">
                  {{ t('themeAdd') }}
                </button>
              </div>
            </div>
          </div>
          <div v-else class="settings-section">
            <h3>{{ t('settingsTabsLanguage') }}</h3>
            <p class="settings-hint">{{ t('language') }}</p>
            <div class="language-grid">
              <button
                v-for="option in languageOptions"
                :key="option.value"
                type="button"
                class="language-card"
                :class="{ 'is-active': language === option.value }"
                @click="language = option.value"
              >
                {{ option.label }}
              </button>
            </div>
          </div>
        </section>
      </template>

      <template v-else>
        <section class="stats-grid" aria-label="资料库概览">
        <article>
          <span class="stat-label">{{ t('allItems') }}</span>
          <strong>{{ stats?.total ?? '—' }}</strong>
          <small>{{ t('statSixTypes') }}</small>
        </article>
        <article>
          <span class="stat-label">{{ t('statCurrent') }}</span>
          <strong>{{ activeResourceCount }}</strong>
          <small>{{ definitionLabel }}</small>
        </article>
        <article>
          <span class="stat-label">{{ t('statUnknownYear') }}</span>
          <strong>{{ unknownYearCount }}</strong>
          <small>{{ t('statWaiting') }}</small>
        </article>
      </section>

      <section class="catalog-panel">
        <div class="catalog-toolbar">
          <form class="search-box" role="search" @submit.prevent="applyItemFilters">
            <LuSearch class="search-box__icon" aria-hidden="true" />
            <input
              v-model="query"
              :placeholder="t('searchPlaceholder', { name: definitionLabel })"
              :aria-label="t('search')"
            />
            <button type="submit">{{ t('search') }}</button>
          </form>
          <SearchableSelect
            v-if="!definition.collection"
            v-model="year"
            :options="yearOptions"
            :label="t('filterYear')"
            searchable
            :show-search-icon="false"
            @update:model-value="applyItemFilters"
          />
          <button
            class="refresh-button"
            type="button"
            :disabled="loadingList || mutating"
            @click="reloadItems"
          >
            <LuRefreshCw aria-hidden="true" />{{ t('refresh') }}
          </button>
        </div>

        <div class="catalog-layout">
          <section class="item-column" aria-label="条目列表">
            <div
              class="view-switch"
              :class="{
                'has-episodes': Boolean(activeResourceGroup.episodes),
                'is-items': resource === activeResourceGroup.primary,
                'is-collection': definition.collection,
                'is-episodes': resource === activeResourceGroup.episodes,
              }"
              role="group"
              :aria-label="`${activeResourceGroup.label}浏览类型`"
            >
              <button
                v-if="activeResourceGroup.episodes"
                :class="{ active: resource === activeResourceGroup.episodes }"
                type="button"
                @click="selectResource(activeResourceGroup.episodes)"
              >
                {{ t('episodes') }}
              </button>
              <button
                :class="{ active: resource === activeResourceGroup.primary }"
                type="button"
                @click="selectResource(activeResourceGroup.primary)"
              >
                {{ t('items') }}
              </button>
              <button
                :class="{ active: resource === activeResourceGroup.collection }"
                type="button"
                @click="selectResource(activeResourceGroup.collection)"
              >
                {{ collectionSwitchLabel }}
              </button>
            </div>
            <div class="column-heading">
              <span>{{ t('name') }}</span>
              <span>{{ t('results', { count: items.length }) }}</span>
            </div>
            <div class="item-list-scroll">
              <div v-if="loadingList" class="list-state">
                <LuLoader2 class="spinner" aria-hidden="true" />
                <p>{{ t('loadingList') }}</p>
              </div>
              <div v-else-if="items.length === 0" class="list-state">
                <LuInbox class="empty-symbol" aria-hidden="true" />
                <h3>{{ t('noItems') }}</h3>
                <p>{{ t('noItemsHint', { name: definitionLabel }) }}</p>
              </div>
              <button
                v-for="item in pagedItems"
                v-else
                :key="item.id"
                class="item-row tone-accent"
                :class="{ active: selected?.id === item.id }"
                type="button"
                @click="selectItem(item)"
              >
                <span class="item-avatar">{{ localizeText(item.title).slice(0, 1).toUpperCase() }}</span>
                <span class="item-copy">
                  <strong>{{ localizeText(item.title) }}</strong>
                  <small
                    ><code>{{ item.id }}</code
                    ><template v-if="!definition.collection">
                      ·
                      {{
                        resource === 'episode'
                          ? t('episodeOfShow', { id: item.show_id ?? '' })
                          : item.year ?? t('yearUnknown')
                      }}</template
                    ></small
                  >
                </span>
                <LuChevronRight class="row-arrow" aria-hidden="true" />
              </button>
            </div>
            <PaginationControl
              v-if="itemTotalPages > 1"
              class="item-pagination"
              :page="itemPage"
              :total-pages="itemTotalPages"
              :label="definitionLabel"
              @update:page="goToItemPage"
            />
          </section>

          <section class="detail-column" aria-live="polite">
            <div v-if="loadingDetail" class="detail-state">
              <LuLoader2 class="spinner" aria-hidden="true" />
              <p>{{ t('loadingDetail') }}</p>
            </div>
            <div v-else-if="!selected" class="detail-state">
              <LuFileSearch class="empty-symbol" aria-hidden="true" />
              <h3>{{ t('selectItem') }}</h3>
              <p>{{ t('selectItemHint') }}</p>
            </div>
            <template v-else>
              <header class="detail-header">
                <div class="detail-title">
                  <p>
                    {{ definitionLabel }} · <code>{{ selected.id }}</code>
                  </p>
                  <h2>{{ selectedName }}</h2>
                  <div class="detail-meta">
                    <span v-if="!definition.collection">{{ selectedYear ?? t('yearUnknown') }}</span>
                    <span v-if="selectedNsfw" class="meta-badge">R18</span>
                    <span v-if="resource === 'show'">{{ showEpisodesLoading ? '…' : t('episodesCount', { count: showEpisodesTotal }) }}</span>
                  </div>
                </div>
                <div class="detail-actions">
                  <button type="button" :disabled="mutating" @click="openEditor(selected)">
                    {{ t('edit') }}
                  </button>
                  <button
                    class="danger-action tone-danger"
                    type="button"
                    :disabled="mutating"
                    @click="deleteSelected"
                  >
                    {{ t('delete') }}
                  </button>
                </div>
              </header>

              <div v-if="selectedNovel" class="detail-content">
                <section class="detail-section">
                  <h3>{{ t('basicInfo') }}</h3>
                  <dl class="property-grid">
                    <div>
                      <dt>{{ t('authors') }}</dt>
                      <dd>{{ selectedNovel.authors.join('、') }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('year') }}</dt>
                      <dd>{{ selectedNovel.year ?? t('statusUnknown') }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('platforms') }}</dt>
                      <dd>{{ selectedNovel.platforms.length }} 个</dd>
                    </div>
                    <div>
                      <dt>{{ t('downloads') }}</dt>
                      <dd>{{ selectedNovel.downloads.length }} 条</dd>
                    </div>
                  </dl>

                </section>
                <section v-if="selectedNovel.summary" class="detail-section">
                  <h3>{{ t('summary') }}</h3>
                  <p class="summary-text">{{ localizeText(selectedNovel.summary) }}</p>

                </section>
                <section class="detail-section">
                  <h3>发布平台</h3>
                  <div v-if="selectedNovel.platforms.length" class="data-list">
                    <article
                      v-for="platform in selectedNovel.platforms"
                      :key="`${platform.name}-${platform.url}`"
                    >
                      <div>
                        <strong>{{ platform.name }}</strong
                        ><small>{{ platform.url ?? t('noUrl') }}</small>
                      </div>
                      <a v-if="platform.url" :href="platform.url" target="_blank" rel="noreferrer">
                        {{ t('open') }} <LuExternalLink aria-hidden="true" />
                      </a>
                    </article>
                  </div>
                  <p v-else class="empty-inline">{{ t('noPlatforms') }}</p>
                </section>
                <section class="detail-section">
                  <h3>下载链接</h3>
                  <div v-if="selectedNovel.downloads.length" class="data-list">
                    <article v-for="download in selectedNovel.downloads" :key="download.url">
                      <span
                        class="status-pill"
                        :class="[
                          `status-${download.status}`,
                          download.status === 'active'
                            ? 'tone-success'
                            : download.status === 'dead'
                              ? 'tone-danger'
                              : 'tone-muted',
                        ]"
                        >{{
                          download.status === 'active'
                            ? t('active')
                            : download.status === 'dead'
                              ? t('dead')
                              : t('statusUnknown')
                        }}</span
                      >
                      <div>
                        <strong>{{ download.label || download.type }}</strong
                        ><small>{{ download.format || download.url }}</small>
                      </div>
                      <a :href="download.url" target="_blank" rel="noreferrer">
                        {{ t('open') }} <LuExternalLink aria-hidden="true" />
                      </a>
                    </article>
                  </div>
                  <p v-else class="empty-inline">{{ t('noDownloads') }}</p>
                </section>
              </div>

              <div v-else-if="selectedMedia" class="detail-content">
                <section class="detail-section">
                  <h3>{{ t('titleInfo') }}</h3>
                  <dl class="property-grid">
                    <div>
                      <dt>{{ t('originalLanguage') }}</dt>
                      <dd>{{ localizeLanguage(selectedMedia.title.original.language) }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('workLanguages') }}</dt>
                      <dd>
                        {{
                          selectedMedia.languages.map((code) => localizeLanguage(code)).join('、') ||
                          t('notRecorded')
                        }}
                      </dd>
                    </div>
                    <div>
                      <dt>{{ t('translationCount') }}</dt>
                      <dd>{{ selectedMedia.title.translations.length }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('platform') }}</dt>
                      <dd>{{ selectedMedia.platform ?? t('notRecorded') }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('airDate') }}</dt>
                      <dd>{{ selectedMedia.date ?? t('notRecorded') }}</dd>
                    </div>
                  </dl>

                </section>
                <section v-if="resource === 'show'" class="detail-section">
                  <div class="section-title-row">
                    <h3>{{ t('episodes') }}</h3>
                    <span>{{ t('episodesCount', { count: showEpisodesTotal }) }}</span>
                  </div>
                  <div v-if="showEpisodesLoading" class="empty-inline">{{ t('loadingEpisodes') }}</div>
                  <div v-else class="episode-tiles">
                    <button
                      v-for="episode in showEpisodes"
                      :key="episode.id"
                      class="episode-tile tone-accent"
                      type="button"
                      @click="viewEpisode(episode)"
                    >
                      <strong class="episode-tile__number">{{ episode.ep }}</strong>
                      <small v-if="localizeText(episode.title)" class="episode-tile__name">{{
                        localizeText(episode.title)
                      }}</small>
                    </button>
                    <button
                      class="episode-tile episode-tile--add tone-accent"
                      type="button"
                      :disabled="mutating"
                      @click="openEpisodeEditor"
                    >
                      <LuPlus class="episode-tile__plus" aria-hidden="true" />
                      <small>{{ t('addEpisode') }}</small>
                    </button>
                  </div>
                  <p v-if="!showEpisodesLoading && !showEpisodes.length" class="empty-inline">
                    {{ t('noEpisodes') }}
                  </p>
                </section>
                <section v-if="selectedMedia.summary" class="detail-section">
                  <h3>{{ t('summary') }}</h3>
                  <p class="summary-text">{{ localizeText(selectedMedia.summary) }}</p>

                </section>
                <section v-if="selectedMedia.images" class="detail-section">
                  <h3>{{ t('cover') }}</h3>
                  <div class="image-links">
                    <a
                      v-for="(url, size) in selectedMedia.images"
                      :key="size"
                      :href="url ?? undefined"
                      :class="{ 'is-empty': !url }"
                      >{{ size }}</a
                    >
                  </div>
                </section>
                <section v-if="selectedMedia.tags.length" class="detail-section">
                  <h3>{{ t('tags') }}</h3>
                  <div class="tag-row">
                    <span
                      v-for="(tag, index) in selectedMedia.tags"
                      :key="tag"
                      draggable="true"
                      :class="{ 'is-dragging': dragActive === 'tags' && dragIndex === index }"
                      :title="t('dragSort')"
                      @dragstart="onSortDragStart('tags', index)"
                      @dragover.prevent
                      @drop="onSortDrop(index)"
                      @dragend="onSortDragEnd"
                      >{{ tag }}</span
                    >
                  </div>
                </section>
                <section class="detail-section">
                  <h3>{{ t('metadataSources') }}</h3>
                  <div v-if="selectedMedia.metadata_sources.length" class="metadata-source-grid">
                    <article
                      v-for="(source, index) in selectedMedia.metadata_sources"
                      :key="`${source.provider}-${source.id}`"
                      class="metadata-source-card tone-info"
                      draggable="true"
                      :class="{ 'is-dragging': dragActive === 'sources' && dragIndex === index }"
                      :title="t('dragSort')"
                      @dragstart="onSortDragStart('sources', index)"
                      @dragover.prevent
                      @drop="onSortDrop(index)"
                      @dragend="onSortDragEnd"
                    >
                      <header>
                        <div class="metadata-source-card__provider">
                          <span class="metadata-source-card__mark">{{
                            source.provider.slice(0, 1).toUpperCase()
                          }}</span>
                          <strong>{{ source.provider }}</strong>
                        </div>
                        <a v-if="source.url" :href="source.url" target="_blank" rel="noreferrer">
                          {{ t('open') }} <LuExternalLink aria-hidden="true" />
                        </a>
                      </header>
                      <code>{{ source.id }}</code>
                      <small v-if="!source.url">{{ t('noUrl') }}</small>
                    </article>
                  </div>
                  <p v-else class="empty-inline">{{ t('noSources') }}</p>
                </section>
                <section class="detail-section">
                  <h3>{{ t('mediaDownloads') }}</h3>
                  <div v-if="selectedMedia.downloads.length" class="data-list data-list--downloads">
                    <article
                      v-for="(download, index) in selectedMedia.downloads"
                      :key="download.url"
                      draggable="true"
                      :class="{ 'is-dragging': dragActive === 'downloads' && dragIndex === index }"
                      :title="t('dragSort')"
                      @dragstart="onSortDragStart('downloads', index)"
                      @dragover.prevent
                      @drop="onSortDrop(index)"
                      @dragend="onSortDragEnd"
                    >
                      <span
                        class="status-pill"
                        :class="[
                          `status-${download.status}`,
                          download.status === 'active'
                            ? 'tone-success'
                            : download.status === 'dead'
                              ? 'tone-danger'
                              : 'tone-muted',
                        ]"
                        >{{
                          download.status === 'active'
                            ? t('active')
                            : download.status === 'dead'
                              ? t('dead')
                              : t('statusUnknown')
                        }}</span
                      >
                      <div>
                        <strong>{{ download.label || download.type }}</strong
                        ><small
                          >{{ t('mediaTracks', { audio: download.audio_languages.join(' / ') || t('notRecorded'), subtitle: download.subtitle_languages.join(' / ') || t('notRecorded') }) }}</small
                        >
                      </div>
                      <a :href="download.url" target="_blank" rel="noreferrer">
                        {{ t('open') }} <LuExternalLink aria-hidden="true" />
                      </a>
                    </article>
                  </div>
                  <p v-else class="empty-inline">{{ t('noDownloads') }}</p>
                </section>
              </div>

              <div v-else-if="selectedCollection" class="detail-content">
                <section v-if="selectedCollection.summary" class="detail-section">
                  <h3>{{ t('summary') }}</h3>
                  <p class="summary-text">{{ localizeText(selectedCollection.summary) }}</p>

                </section>
                <section class="detail-section">
                  <div class="section-title-row">
                    <h3>{{ t('collectionMembers') }}</h3>
                    <span
                      >{{
                        selectedCollectionGroups.reduce((total, [, ids]) => total + ids.length, 0)
                      }}
                      {{ t('membersCount', { count: collectionMemberCount }) }}</span
                    >
                  </div>
                  <div v-if="selectedCollectionGroups.length" class="collection-groups">
                    <article
                      v-for="([number, ids], groupIndex) in selectedCollectionGroups"
                      :key="number"
                    >
                      <div class="group-number">
                        <small>{{ t(groupLabelKey) }}</small
                        ><strong>{{ number }}</strong>
                      </div>
                      <ol>
                        <li v-for="(id, index) in ids" :key="id">
                          <span>{{ groupIndex + 1 }}.{{ index + 1 }}</span>
                          <div>
                            <strong>{{ memberName(id) }}</strong
                            ><code>{{ id }}</code>
                          </div>
                        </li>
                      </ol>
                    </article>
                  </div>
                  <p v-else class="empty-inline">{{ t('noMembers') }}</p>
                </section>
              </div>

              <div v-else-if="selectedEpisode" class="detail-content">
                <section class="detail-section">
                  <h3>{{ t('episodeInfo') }}</h3>
                  <dl class="property-grid">
                    <div>
                      <dt>{{ t('belongsShow') }}</dt>
                      <dd>{{ showLabel(selectedEpisode.show_id) }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('type') }}</dt>
                      <dd>{{ episodeTypeLabel(selectedEpisode.type) }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('sort') }}</dt>
                      <dd>{{ selectedEpisode.sort }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('episodeNumber') }}</dt>
                      <dd>{{ selectedEpisode.ep }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('airDate') }}</dt>
                      <dd>{{ selectedEpisode.airdate ?? t('notRecorded') }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('duration') }}</dt>
                      <dd>{{ formatDuration(selectedEpisode.duration) || t('notRecorded') }}</dd>
                    </div>
                  </dl>
                </section>
                <section v-if="selectedEpisode.summary" class="detail-section">
                  <h3>{{ t('summary') }}</h3>
                  <p class="summary-text">{{ localizeText(selectedEpisode.summary) }}</p>

                </section>
                <section class="detail-section">
                  <h3>下载链接</h3>
                  <div v-if="selectedEpisode.downloads.length" class="data-list data-list--downloads">
                    <article
                      v-for="(download, index) in selectedEpisode.downloads"
                      :key="download.url"
                      draggable="true"
                      :class="{ 'is-dragging': dragActive === 'downloads' && dragIndex === index }"
                      :title="t('dragSort')"
                      @dragstart="onSortDragStart('downloads', index)"
                      @dragover.prevent
                      @drop="onSortDrop(index)"
                      @dragend="onSortDragEnd"
                    >
                      <span
                        class="status-pill"
                        :class="[
                          `status-${download.status}`,
                          download.status === 'active'
                            ? 'tone-success'
                            : download.status === 'dead'
                              ? 'tone-danger'
                              : 'tone-muted',
                        ]"
                        >{{
                          download.status === 'active'
                            ? t('active')
                            : download.status === 'dead'
                              ? t('dead')
                              : t('statusUnknown')
                        }}</span
                      >
                      <div>
                        <strong>{{ download.label || download.type }}</strong
                        ><small
                          >{{ t('mediaTracks', { audio: download.audio_languages.join(' / ') || t('notRecorded'), subtitle: download.subtitle_languages.join(' / ') || t('notRecorded') }) }}</small
                        >
                      </div>
                      <a :href="download.url" target="_blank" rel="noreferrer">
                        {{ t('open') }} <LuExternalLink aria-hidden="true" />
                      </a>
                    </article>
                  </div>
                  <p v-else class="empty-inline">{{ t('noDownloads') }}</p>
                </section>
              </div>
            </template>
          </section>
        </div>
      </section>
      </template>
    </main>
    <Toaster
      position="bottom-right"
      :theme="displayMode"
      rich-colors
      close-button
      :toast-options="{ duration: 4800 }"
    />
    <ItemForm
      v-if="editorOpen"
      :resource="editorResource"
      :initial="editorInitial"
      :default-show-id="editorDefaultShowId"
      :members="members"
      :busy="mutating"
      @submit="saveItem"
      @cancel="closeEditor"
    />
  </div>
</template>

<style scoped>
.app-shell {
  height: 100vh;
  overflow: hidden;
}
.sidebar {
  position: fixed;
  inset: 0 auto 0 0;
  z-index: 10;
  width: 238px;
  display: flex;
  flex-direction: column;
  padding: 24px 14px 16px;
  border-right: 1px solid var(--line);
  background: var(--sidebar);
}
.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 6px 22px;
}
.brand__mark {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  border-radius: 10px;
  background: var(--accent);
  color: var(--crust);
  font-family: var(--font-display);
  font-size: 18px;
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--text) 15%, transparent);
}
.brand__copy strong {
  display: block;
  font-family: var(--font-display);
  font-size: 14px;
  letter-spacing: 0.01em;
}
.resource-nav {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.resource-nav__title {
  margin: 0 8px 8px;
  color: var(--text-tertiary);
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.16em;
}
.resource-nav__item {
  display: grid;
  grid-template-columns: 8px 1fr auto;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 40px;
  padding: 0 12px;
  border: 0;
  border-radius: 9px;
  background: transparent;
  color: var(--text-secondary);
  font: inherit;
  font-size: 13px;
  text-align: left;
  cursor: pointer;
  transition:
    background 0.15s ease,
    color 0.15s ease;
}
.resource-nav__item:hover {
  background: var(--surface-hover);
}
.resource-nav__item.is-active {
  background: var(--tone-soft, var(--surface-active));
  color: var(--tone, var(--accent));
  box-shadow: 0 1px 4px var(--shadow);
  font-weight: 750;
}
.resource-nav__dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--muted);
}
.resource-nav__item.is-active .resource-nav__dot {
  background: var(--tone, var(--accent));
  box-shadow: 0 0 0 3px var(--tone-soft, var(--green-soft));
}
.resource-nav__count {
  min-width: 23px;
  padding: 3px 6px;
  border-radius: 10px;
  background: var(--surface-subtle);
  color: var(--muted);
  font-size: 10px;
  text-align: center;
}
.resource-nav__item.is-active .resource-nav__count {
  background: var(--tone-soft, var(--green-soft));
  color: var(--tone, var(--accent));
}
.sidebar-footer {
  display: grid;
  gap: 6px;
  margin-top: 14px;
}
.sidebar-footer__entry {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 7px;
  min-height: 40px;
  padding: 0 12px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface);
  color: var(--text-secondary);
  font-size: 13px;
  font-weight: 700;
  cursor: pointer;
}
.sidebar-footer__entry span {
  color: var(--text-tertiary);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.08em;
}
.sidebar-footer__entry strong {
  font-family: var(--font-display);
  font-size: 14px;
  color: var(--accent);
}
.sidebar-footer__entry:hover {
  border-color: var(--tone, var(--control-border));
}
.sidebar-footer__entry.is-active {
  border-color: var(--tone, var(--green));
  background: var(--tone-soft, var(--green-soft));
  color: var(--tone, var(--green-strong));
}
.settings-mode {
  margin-bottom: 12px;
}
.settings-note {
  margin: 0 0 12px;
  color: var(--text-tertiary);
  font-size: 10px;
}
.provider-list {
  display: grid;
  gap: 8px;
}
.provider-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  padding: 10px 13px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
  cursor: pointer;
}
.provider-row.is-enabled {
  border-color: var(--tone, var(--green));
}
.provider-row.is-expanded {
  border-color: var(--tone, var(--control-border));
}
.provider-row__name {
  font-family: var(--font-display);
  font-size: 14px;
}
.provider-status {
  padding: 2px 7px;
  border-radius: 6px;
  background: var(--green-soft);
  color: var(--green-strong);
  font-size: 9px;
}
.switch-toggle {
  position: relative;
  display: inline-flex;
  align-items: center;
  flex-shrink: 0;
  cursor: pointer;
}
.switch-toggle input {
  position: absolute;
  width: 0;
  height: 0;
  opacity: 0;
}
.switch-toggle__track {
  position: relative;
  width: 34px;
  height: 18px;
  border: 1px solid var(--control-border);
  border-radius: 999px;
  background: var(--surface-strong);
  transition: background 0.15s ease, border-color 0.15s ease;
}
.switch-toggle__track::after {
  content: '';
  position: absolute;
  top: 2px;
  left: 2px;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: var(--text-tertiary);
  transition: transform 0.15s ease, background 0.15s ease;
}
.switch-toggle input:checked + .switch-toggle__track {
  border-color: var(--tone, var(--green));
  background: var(--tone-soft, var(--green-soft));
}
.switch-toggle input:checked + .switch-toggle__track::after {
  transform: translateX(16px);
  background: var(--tone, var(--green));
}
.settings-no-config {
  margin: 0;
  color: var(--text-tertiary);
  font-size: 11px;
}
.settings-state {
  display: flex;
  align-items: center;
  gap: 10px;
  margin: 0 0 12px;
  color: var(--text-tertiary);
  font-size: 11px;
}
.settings-state--error {
  color: var(--red, var(--text-secondary));
}
.metadata-category {
  margin-bottom: 18px;
}
.metadata-category h4 {
  margin: 0 0 10px;
  font-family: var(--font-display);
  font-size: 13px;
  color: var(--text-secondary);
}
.theme-form__sub {
  margin: 14px 0 6px;
  font-family: var(--font-display);
  font-size: 13px;
}
.theme-colors {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  gap: 8px;
  margin-bottom: 14px;
}
.theme-color-field {
  display: grid;
  gap: 4px;
}
.theme-color-field span {
  color: var(--text-tertiary);
  font-size: 9px;
  font-weight: 700;
}
.theme-color-field input {
  min-height: 30px;
  padding: 0 9px;
  border: 1px solid var(--control-border);
  border-radius: 7px;
  background: var(--surface-strong);
  color: var(--ink);
  font-size: 11px;
}

.provider-actions {
  display: flex;
  gap: 6px;
  margin-left: auto;
}
.provider-config {
  flex-basis: 100%;
  margin-top: 2px;
  padding-top: 12px;
  border-top: 1px solid var(--line);
}
.theme-group {
  margin-bottom: 18px;
}
.theme-group h4 {
  margin: 0 0 10px;
  font-family: var(--font-display);
  font-size: 13px;
  color: var(--text-secondary);
}
.settings-tabs {
  position: relative;
  isolation: isolate;
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 3px;
  width: fit-content;
  margin-left: max(0px, calc((100% - var(--settings-column)) / 2));
  padding: 3px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
}
.settings-tabs::before {
  content: '';
  position: absolute;
  z-index: 0;
  inset: 3px auto 3px 3px;
  width: calc(25% - 4.5px);
  border-radius: 8px;
  background: var(--surface-active);
  transition: transform 0.18s ease;
}
.settings-tabs[data-tab='1']::before {
  transform: translateX(calc(100% + 3px));
}
.settings-tabs[data-tab='2']::before {
  transform: translateX(calc(200% + 6px));
}
.settings-tabs[data-tab='3']::before {
  transform: translateX(calc(300% + 9px));
}
.settings-tabs button {
  position: relative;
  z-index: 1;
  min-height: 30px;
  padding: 0 14px;
  border: 0;
  background: transparent;
  color: var(--text-secondary);
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
  white-space: nowrap;
}
.settings-tabs button.active {
  color: var(--accent);
}
.settings-panel {
  min-height: 0;
  overflow-y: auto;
  padding: 20px 0 0;
}
.settings-section {
  max-width: var(--settings-column);
  margin-inline: auto;
}
.settings-section h3 {
  margin: 0 0 6px;
  font-family: var(--font-display);
  font-size: 16px;
}
.settings-hint {
  margin: 0 0 18px;
  color: var(--text-tertiary);
  font-size: 11px;
  line-height: 1.7;
}
.settings-field {
  display: grid;
  gap: 5px;
  margin-bottom: 14px;
}
.settings-field > span {
  color: var(--text-secondary);
  font-size: 10px;
  font-weight: 700;
}
.settings-field input {
  min-height: 34px;
  padding: 0 11px;
  border: 1px solid var(--control-border);
  border-radius: 8px;
  background: var(--surface-strong);
  color: var(--ink);
  font-size: 12px;
}
.settings-field--swatch {
  grid-template-columns: 1fr 36px;
  align-items: end;
}
.settings-swatch {
  height: 34px;
  border: 1px solid var(--control-border);
  border-radius: 8px;
}
.settings-actions {
  display: flex;
  gap: 8px;
  margin-top: 4px;
}
.settings-action {
  min-height: 34px;
  padding: 0 14px;
  border: 1px solid var(--control-border);
  border-radius: 8px;
  background: var(--surface-strong);
  color: var(--text-secondary);
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
}
.mode-switch {
  display: inline-flex;
  gap: 2px;
  padding: 3px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface);
}
.mode-switch button {
  min-height: 32px;
  padding: 0 13px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--text-secondary);
  font-size: 10px;
  font-weight: 700;
  cursor: pointer;
  white-space: nowrap;
}
.mode-switch button.active {
  background: var(--tone-soft, var(--surface-active));
  color: var(--tone, var(--accent));
}
.provider-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
  gap: 14px;
}
.provider-card {
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: 11px;
  background: var(--surface);
}
.provider-card.is-enabled {
  border-color: var(--tone, var(--green));
}
.provider-card header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12px;
}
.provider-card header strong {
  font-family: var(--font-display);
  font-size: 15px;
}
.provider-toggle {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--text-secondary);
  font-size: 10px;
  font-weight: 700;
  cursor: pointer;
}
.metadata-search {
  display: flex;
  gap: 6px;
  margin-top: 10px;
}
.metadata-search input {
  min-height: 32px;
  min-width: 0;
  flex: 1;
  padding: 0 10px;
  border: 1px solid var(--control-border);
  border-radius: 8px;
  background: var(--surface-strong);
  color: var(--ink);
  font-size: 11px;
}
.metadata-results {
  display: grid;
  gap: 6px;
  margin-top: 10px;
}
.metadata-result {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px;
  border: 1px solid var(--line);
  border-radius: 8px;
}
.metadata-result img {
  width: 32px;
  height: 44px;
  object-fit: cover;
  border-radius: 4px;
}
.metadata-result strong {
  display: block;
  font-size: 11px;
}
.metadata-result small {
  color: var(--text-tertiary);
  font-size: 9px;
}
.theme-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
  gap: 12px;
}
.theme-card {
  padding: 13px;
  border: 1px solid var(--line);
  border-radius: 11px;
  background: var(--surface);
  cursor: pointer;
}
.theme-card.is-active {
  border-color: var(--tone, var(--green));
  background: var(--tone-soft, var(--surface-active));
}
.theme-card header {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
}
.theme-card header strong {
  font-family: var(--font-display);
  font-size: 14px;
}
.theme-mode-badge {
  margin-left: auto;
  padding: 3px 7px;
  border-radius: 6px;
  background: var(--surface-strong);
  color: var(--text-tertiary);
  font-size: 9px;
}
.theme-accents {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.accent-dot {
  width: 18px;
  height: 18px;
  padding: 0;
  border: 2px solid var(--surface);
  border-radius: 50%;
  cursor: pointer;
}
.accent-dot.is-active {
  box-shadow: 0 0 0 2px var(--accent);
}
.theme-form {
  max-width: 420px;
  margin-top: 22px;
  padding-top: 18px;
  border-top: 1px solid var(--line);
}
.theme-form h4 {
  margin: 0 0 6px;
  font-family: var(--font-display);
  font-size: 14px;
}
.theme-form__mode {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 14px;
}
.theme-form__mode > span {
  color: var(--text-secondary);
  font-size: 10px;
  font-weight: 700;
}
.theme-form__accents {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  min-height: 18px;
  margin-bottom: 14px;
}
.language-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
  gap: 10px;
}
.language-card {
  min-height: 44px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
  color: var(--text-secondary);
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
}
.language-card.is-active {
  border-color: var(--tone, var(--green));
  background: var(--tone-soft, var(--surface-active));
  color: var(--tone, var(--accent));
}

.workspace {
  /* 设置页内容列宽度：内容块居中，分类标签行与之左对齐 */
  --settings-column: 820px;
  height: 100vh;
  min-width: 0;
  display: grid;
  grid-template-rows: auto auto minmax(0, 1fr);
  margin-left: 238px;
  padding: 0 32px 32px;
  overflow: hidden;
}
.topbar {
  height: 91px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  border-bottom: 1px solid var(--line);
}
.breadcrumb {
  margin: 0 0 4px;
  color: var(--text-tertiary);
  font-size: 10px;
  letter-spacing: 0.08em;
}
.topbar h1 {
  margin: 0;
  font-family: var(--font-display);
  font-size: 26px;
  font-weight: 650;
}
.topbar-actions {
  display: flex;
  align-items: center;
  gap: 9px;
}
.appearance-controls {
  display: flex;
  gap: 7px;
}
.appearance-controls label {
  display: flex;
  align-items: center;
  gap: 6px;
}
.appearance-controls label > span:not(.accent-swatch) {
  color: var(--text-tertiary);
  font-size: 9px;
}
.appearance-controls :deep(.searchable-select) {
  width: 112px;
  font-size: 10px;
}
.accent-swatch {
  width: 11px;
  height: 11px;
  border-radius: 50%;
  background: var(--accent);
  box-shadow: 0 0 0 3px var(--green-soft);
}
.primary-action {
  min-height: 40px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  padding: 0 17px;
  border: 1px solid var(--tone);
  border-radius: 9px;
  background: var(--tone-soft);
  color: var(--tone);
  font-weight: 750;
  cursor: pointer;
  box-shadow: 0 5px 14px var(--shadow);
}
.primary-action__icon {
  width: 17px;
  height: 17px;
  flex: 0 0 auto;
}
.stats-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 14px;
  padding: 21px 0;
}
.stats-grid article {
  min-height: 108px;
  padding: 17px 18px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface);
}
.stat-label,
.stats-grid small {
  display: block;
  color: var(--text-tertiary);
  font-size: 10px;
}
.stats-grid strong {
  display: block;
  margin: 7px 0 4px;
  font-family: var(--font-display);
  font-size: 25px;
}
.catalog-panel {
  min-height: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
  box-shadow: 0 10px 34px var(--shadow);
}
.catalog-toolbar {
  display: flex;
  gap: 10px;
  padding: 14px 16px;
  border-bottom: 1px solid var(--line);
}
.search-box {
  height: 39px;
  flex: 1;
  display: flex;
  align-items: center;
  gap: 8px;
  padding-left: 12px;
  border: 1px solid var(--control-border);
  border-radius: 9px;
  background: var(--surface-strong);
}
.search-box__icon {
  width: 17px;
  height: 17px;
  flex: 0 0 auto;
  color: var(--text-tertiary);
}
.search-box input {
  min-width: 0;
  flex: 1;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--ink);
  font: inherit;
  font-size: 12px;
}
.search-box button {
  align-self: stretch;
  padding: 0 14px;
  border: 0;
  border-left: 1px solid var(--line);
  background: transparent;
  color: var(--green-strong);
  font-size: 11px;
  font-weight: 750;
  cursor: pointer;
}
.catalog-toolbar > :deep(.searchable-select),
.refresh-button {
  min-width: 120px;
}
.catalog-toolbar > :deep(.searchable-select) {
  flex: 0 0 120px;
}
.refresh-button {
  min-width: 74px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 0 11px;
  border: 1px solid var(--control-border);
  border-radius: 9px;
  background: var(--surface-strong);
  color: var(--text-secondary);
  font-size: 11px;
  cursor: pointer;
}
.refresh-button svg {
  width: 14px;
  height: 14px;
}
.catalog-layout {
  min-height: 0;
  flex: 1;
  display: grid;
  grid-template-columns: minmax(290px, 35%) 1fr;
}
.item-column {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border-right: 1px solid var(--line);
}
.view-switch {
  position: relative;
  isolation: isolate;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 3px;
  margin: 10px 12px 0;
  padding: 3px;
  border: 1px solid var(--control-border);
  border-radius: 8px;
  background: var(--surface);
}
.view-switch.has-episodes {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}
.view-switch::before {
  content: '';
  position: absolute;
  z-index: 0;
  top: 3px;
  bottom: 3px;
  left: 3px;
  width: calc(50% - 4.5px);
  border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
  border-radius: 6px;
  background: var(--green-soft);
  box-shadow: 0 2px 6px var(--shadow);
  transition: transform 0.2s ease;
}
/* 两段（条目 / 系列）：来源位置固定在第一格，仅有系列需要右移 */
.view-switch.is-collection::before {
  transform: translateX(calc(100% + 3px));
}
/* 三段（单集 / 条目 / 系列） */
.view-switch.has-episodes::before {
  width: calc(33.3333% - 4.5px);
}
.view-switch.has-episodes.is-items::before {
  transform: translateX(calc(100% + 3px));
}
.view-switch.has-episodes.is-collection::before {
  transform: translateX(calc(200% + 6px));
}
.view-switch button {
  position: relative;
  z-index: 1;
  min-height: 28px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--text-tertiary);
  font: inherit;
  font-size: 10px;
  font-weight: 700;
  cursor: pointer;
  transition: color 0.2s ease;
}
.view-switch button.active {
  color: var(--accent);
}
.item-list-scroll {
  min-height: 0;
  flex: 1;
  overflow-y: auto;
}
.item-pagination {
  padding: 10px 12px;
  border-top: 1px solid var(--line);
}
.column-heading {
  height: 38px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 17px;
  border-bottom: 1px solid var(--line);
  color: var(--text-tertiary);
  font-size: 9px;
  font-weight: 800;
  letter-spacing: 0.1em;
}
.item-row {
  width: 100%;
  min-height: 67px;
  display: grid;
  grid-template-columns: 38px 1fr auto;
  align-items: center;
  gap: 11px;
  padding: 10px 13px;
  border: 0;
  border-bottom: 1px solid var(--line);
  background: transparent;
  color: var(--ink);
  text-align: left;
  cursor: pointer;
}
.item-row:hover {
  background: var(--surface-hover);
}
.item-row.active {
  background: var(--surface-active);
  box-shadow: inset 3px 0 var(--green);
}
.item-avatar {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  border-radius: 10px;
  background: var(--surface-subtle);
  color: var(--text-secondary);
  font-family: var(--font-display);
  font-size: 14px;
}
.item-row.active .item-avatar {
  background: var(--green-soft);
  color: var(--green-strong);
}
.item-copy {
  min-width: 0;
}
.item-copy strong,
.item-copy small {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.item-copy strong {
  font-size: 12px;
}
.item-copy small {
  margin-top: 5px;
  color: var(--text-tertiary);
  font-size: 9px;
}
.item-copy code {
  color: var(--muted);
}
.row-arrow {
  width: 18px;
  height: 18px;
  color: var(--muted);
}
.detail-column {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--surface);
}
.list-state,
.detail-state {
  min-height: 320px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 30px;
  color: var(--text-tertiary);
  text-align: center;
}
.detail-state {
  min-height: 0;
  flex: 1;
}
.list-state h3,
.detail-state h3 {
  margin: 10px 0 3px;
  color: var(--text-secondary);
  font-size: 14px;
}
.list-state p,
.detail-state p {
  margin: 4px 0;
  font-size: 11px;
}
.empty-symbol {
  width: 38px;
  height: 38px;
  color: var(--muted);
}
.spinner {
  width: 24px;
  height: 24px;
  color: var(--green);
  animation: spin 0.8s linear infinite;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
.detail-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 18px;
  padding: 25px 27px 20px;
  border-bottom: 1px solid var(--line);
}
.detail-title {
  min-width: 0;
}
.detail-title > p {
  margin: 0 0 7px;
  color: var(--text-tertiary);
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.08em;
}
.detail-title h2 {
  margin: 0;
  font-family: var(--font-display);
  font-size: 25px;
  font-weight: 650;
}
.detail-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
  margin-top: 11px;
}
.detail-meta span {
  max-width: 100%;
  overflow: hidden;
  padding: 4px 8px;
  border-radius: 5px;
  background: var(--surface-subtle);
  color: var(--text-tertiary);
  font-size: 9px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.detail-meta .meta-badge {
  background: var(--red-soft, var(--surface-subtle));
  color: var(--red);
  font-weight: 800;
}
.detail-actions {
  display: flex;
  gap: 7px;
  flex-shrink: 0;
}
.detail-actions button {
  min-height: 33px;
  padding: 0 12px;
  white-space: nowrap;
  border: 1px solid var(--control-border);
  border-radius: 8px;
  background: var(--surface-strong);
  color: var(--text-secondary);
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
}
.detail-actions .danger-action {
  border-color: var(--tone, var(--red));
  color: var(--tone, var(--red));
}
.episode-tiles {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(70px, 1fr));
  gap: 10px;
  padding-top: 2px;
}
.episode-tile {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  min-height: 58px;
  padding: 6px 4px;
  border: 1px solid var(--control-border);
  border-radius: 9px;
  background: var(--surface-strong);
  color: var(--tone, var(--text-secondary));
  cursor: pointer;
  overflow: hidden;
}
.episode-tile:hover {
  border-color: var(--tone, var(--control-border));
  background: var(--tone-soft, var(--surface-hover));
}
.episode-tile__number {
  color: var(--tone, var(--text-secondary));
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 800;
  line-height: 1.1;
}
.episode-tile__name {
  max-width: 100%;
  overflow: hidden;
  color: var(--text-secondary);
  font-size: 9px;
  font-weight: 700;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.episode-tile--add {
  border-style: dashed;
  background: transparent;
  color: var(--tone, var(--text-tertiary));
}
.episode-tile--add:hover {
  background: var(--tone-soft, var(--surface-hover));
}
.episode-tile__plus {
  font-size: 17px;
}
.section-action {
  min-height: 26px;
  padding: 0 10px;
  border: 1px solid var(--tone);
  border-radius: 7px;
  background: var(--tone-soft);
  color: var(--tone);
  font-size: 10px;
  font-weight: 700;
  cursor: pointer;
  white-space: nowrap;
}
.detail-content {
  min-height: 0;
  flex: 1;
  overflow-y: auto;
  padding: 0 27px 30px;
}
.detail-section {
  padding: 21px 0;
  border-bottom: 1px solid var(--line);
}
.detail-section:last-child {
  border-bottom: 0;
}
.detail-section > h3,
.section-title-row h3 {
  margin: 0 0 14px;
  color: var(--text-secondary);
  font-size: 12px;
  font-weight: 800;
}
.property-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
  margin: 0;
}
.property-grid div {
  padding: 11px;
  border-radius: 8px;
  background: var(--surface-subtle);
}
.property-grid dt {
  color: var(--text-tertiary);
  font-size: 9px;
}
.property-grid dd {
  overflow: hidden;
  margin: 5px 0 0;
  font-size: 11px;
  font-weight: 700;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.data-list article {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 47px;
  padding: 8px 4px;
  border-top: 1px solid var(--line);
}
.data-list article:first-child {
  border-top: 0;
}
.data-list article > div {
  min-width: 0;
  flex: 1;
}
.data-list strong,
.data-list small {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.data-list strong {
  font-size: 11px;
}
.data-list small {
  margin-top: 3px;
  color: var(--text-tertiary);
  font-size: 9px;
}
.data-list a {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  color: var(--green-strong);
  font-size: 10px;
  font-weight: 750;
  text-decoration: none;
}
.data-list a svg {
  width: 12px;
  height: 12px;
}
.metadata-source-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(200px, 280px));
  gap: 10px;
}
.metadata-source-card {
  min-width: 0;
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface-subtle);
}
.metadata-source-card header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.metadata-source-card__provider {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 8px;
}
.metadata-source-card__mark {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  border-radius: 8px;
  background: var(--tone-soft);
  color: var(--tone);
  font-weight: 800;
}
.metadata-source-card strong,
.metadata-source-card code,
.metadata-source-card small {
  display: block;
}
.metadata-source-card strong {
  font-size: 11px;
  text-transform: capitalize;
}
.metadata-source-card code {
  margin-top: 12px;
  color: var(--text-tertiary);
  font-size: 10px;
  overflow-wrap: anywhere;
}
.metadata-source-card small {
  margin-top: 10px;
  font-size: 9px;
}
.metadata-source-card header a {
  flex: 0 0 auto;
  margin: 0;
  color: var(--tone);
  font-size: 9px;
  font-weight: 750;
  text-decoration: none;
}
.metadata-source-card header a {
  display: inline-flex;
  align-items: center;
  gap: 3px;
}
.metadata-source-card header a svg {
  width: 11px;
  height: 11px;
}
.metadata-source-card small {
  color: var(--text-tertiary);
}
.status-pill {
  padding: 4px 7px;
  border-radius: 10px;
  background: var(--tone-soft);
  color: var(--tone);
  font-size: 8px;
  font-weight: 800;
}
.tag-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 12px;
}
.tag-row span {
  padding: 5px 8px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface-hover);
  color: var(--text-secondary);
  font-size: 9px;
}
.tag-row span.is-current {
  border-color: var(--green);
  background: var(--green-soft);
  color: var(--green-strong);
  font-weight: 700;
}
.tag-row span[draggable='true'] {
  cursor: grab;
}
.tag-row span.is-dragging,
.metadata-source-card.is-dragging,
.data-list article.is-dragging {
  opacity: 0.4;
}
.metadata-source-card[draggable='true'],
.data-list article[draggable='true'] {
  cursor: grab;
}
.empty-inline {
  margin: 0;
  color: var(--text-tertiary);
  font-size: 10px;
}
.summary-text {
  margin: 0;
  color: var(--text-secondary);
  font-size: 11px;
  line-height: 1.7;
  white-space: pre-wrap;
}
.image-links {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
}
.image-links a {
  padding: 5px 10px;
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--surface-hover);
  color: var(--green-strong);
  font-size: 10px;
  text-decoration: none;
}
.image-links a.is-empty {
  color: var(--text-tertiary);
  opacity: 0.6;
}
.section-title-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.section-title-row span {
  color: var(--text-tertiary);
  font-size: 9px;
}
.collection-groups article {
  display: grid;
  grid-template-columns: 64px 1fr;
  gap: 16px;
  padding: 13px 0;
  border-top: 1px solid var(--line);
}
.collection-groups article:first-child {
  border-top: 0;
}
.group-number {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  align-self: start;
  min-height: 54px;
  border-radius: 9px;
  background: var(--green-soft);
}
.group-number small {
  color: var(--muted);
  font-size: 8px;
}
.group-number strong {
  margin-top: 2px;
  color: var(--green-strong);
  font-family: var(--font-display);
  font-size: 19px;
}
.collection-groups ol {
  margin: 0;
  padding: 0;
  list-style: none;
}
.collection-groups li {
  display: grid;
  grid-template-columns: 36px 1fr;
  gap: 8px;
  padding: 7px 0;
}
.collection-groups li > span {
  color: var(--text-tertiary);
  font-size: 9px;
}
.collection-groups li strong,
.collection-groups li code {
  display: block;
}
.collection-groups li strong {
  font-size: 11px;
}
.collection-groups li code {
  margin-top: 3px;
  color: var(--text-tertiary);
  font-size: 9px;
}
@media (max-width: 1050px) {
  .stats-grid {
    grid-template-columns: repeat(3, 1fr);
  }
  .catalog-layout {
    grid-template-columns: 310px 1fr;
  }
  .property-grid {
    grid-template-columns: repeat(2, 1fr);
  }
}
@media (max-width: 780px) {
  .app-shell {
    height: auto;
    overflow: visible;
  }
  .sidebar {
    position: static;
    width: 100%;
    height: auto;
    padding: 14px;
  }
  .brand {
    padding-bottom: 12px;
  }
  .resource-nav {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 5px;
  }
  .resource-nav__title {
    grid-column: 1 / -1;
  }
  .resource-nav__item {
    grid-template-columns: 7px 1fr;
    padding: 0 9px;
  }
  .resource-nav__count {
    display: none;
  }
  .sidebar-footer {
    margin-top: 12px;
  }
  .workspace {
    height: auto;
    display: block;
    margin-left: 0;
    padding: 0 14px 24px;
    overflow: visible;
  }
  .topbar {
    min-height: 75px;
    height: auto;
    flex-wrap: wrap;
    gap: 12px;
    padding: 12px 0;
  }
  .topbar-actions {
    flex-wrap: wrap;
  }
  .catalog-panel {
    display: block;
    overflow: visible;
  }
  .catalog-layout {
    min-height: 0;
    grid-template-columns: 1fr;
  }
  .item-column {
    display: block;
    overflow: visible;
    border-right: 0;
    border-bottom: 1px solid var(--line);
  }
  .item-list-scroll {
    overflow: visible;
  }
  .detail-column {
    min-height: 400px;
    display: block;
    overflow: visible;
  }
  .detail-content {
    overflow: visible;
  }
  .detail-state {
    min-height: 360px;
  }
}
@media (max-width: 540px) {
  .resource-nav {
    grid-template-columns: repeat(2, 1fr);
  }
  .stats-grid {
    grid-template-columns: repeat(2, 1fr);
  }
  .stats-grid article {
    min-height: 92px;
  }
  .catalog-toolbar {
    flex-wrap: wrap;
  }
  .search-box {
    flex-basis: 100%;
  }
  .catalog-toolbar > :deep(.searchable-select) {
    flex: 1;
  }
  .detail-header {
    flex-direction: column;
    padding: 20px;
  }
  .detail-content {
    padding: 0 20px 24px;
  }
  .property-grid {
    grid-template-columns: repeat(2, 1fr);
  }
  .appearance-controls {
    order: 2;
    flex-basis: 100%;
  }
  .appearance-controls label {
    flex: 1;
  }
  .appearance-controls :deep(.searchable-select) {
    min-width: 0;
    width: 100%;
  }
}
</style>
