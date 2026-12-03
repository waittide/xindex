<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, toRaw, watch } from 'vue'
import { LuArrowDown, LuArrowUp, LuDownload, LuPlus, LuX } from 'vue-icons-plus/lu'
import { LuLanguages } from 'vue-icons-plus/lu'
import { toast } from 'vue-sonner'
import { LANGUAGE_OPTIONS } from './languages'
import LanguageMultiSelect from './LanguageMultiSelect.vue'
import SearchableSelect from './SearchableSelect.vue'
import { formatDuration, parseDuration } from '../duration'
import { translateText } from '../settings'
import { t, resourceLabelKey } from '../i18n'
import { localizeTitle } from '../i18n'
import {
  METADATA_CATEGORY_IDS,
  enabledMetadataProviders,
  loadProviders,
  searchMetadata,
  type MetadataCandidate,
  type MetadataCategoryId,
  type RegisteredProvider,
} from '../settings'

import type {
  Episode,
  EpisodeType,
  Images,
  LibraryModel,
  LinkStatus,
  Media,
  MediaDownload,
  MetadataSource,
  MovieCollection,
  Novel,
  NovelCollection,
  NovelDownload,
  Platform,
  ResourceName,
  ShowCollection,
  Translation,
  ItemSummary,
} from '../types'
import { RESOURCES } from '../types'

interface CollectionGroupEditor {
  number: string
  ids: number[]
  picker: string
}

interface EditorState {
  id: number
  nsfw: boolean
  year: number | null
  authors: string[]
  platforms: Platform[]
  novelDownloads: NovelDownload[]
  originalText: string
  originalLanguage: string
  translations: Translation[]
  languages: string[]
  metadataSources: MetadataSource[]
  mediaDownloads: MediaDownload[]
  groups: CollectionGroupEditor[]
  platform: string
  date: string
  summaryText: string
  summaryLanguage: string
  summaryTranslations: Translation[]
  tags: string[]
  images: Images
  showIdPicker: string
  episodeType: EpisodeType
  sort: number
  ep: number
  airdate: string
  duration: number | null
  durationText: string
}

const props = defineProps<{
  resource: ResourceName
  initial?: LibraryModel
  members: ItemSummary[]
  busy: boolean
  defaultShowId?: number
}>()

const emit = defineEmits<{
  submit: [payload: unknown]
  cancel: []
}>()

const formError = ref('')
const linkStatusOptions = [
  { value: 'unknown', label: '未知' },
  { value: 'active', label: '有效' },
  { value: 'dead', label: '失效' },
]

function clone<T>(value: T): T {
  return structuredClone(toRaw(value))
}

const emptyNovelDownload = (): NovelDownload => ({
  type: '',
  url: '',
  label: '',
  format: '',
  status: 'unknown',
  note: '',
})

const emptyMediaDownload = (): MediaDownload => ({
  type: '',
  url: '',
  label: '',
  status: 'unknown',
  audio_languages: [],
  subtitle_languages: [],
  note: '',
})

function emptyState(): EditorState {
  return {
    id: 0,
    nsfw: false,
    year: null,
    authors: [''],
    platforms: [],
    novelDownloads: [],
    originalText: '',
    originalLanguage: 'und',
    translations: [],
    languages: [],
    metadataSources: [],
    mediaDownloads: [],
    groups: [{ number: '1', ids: [], picker: '' }],
    platform: '',
    date: '',
    summaryText: '',
    summaryLanguage: 'und',
    summaryTranslations: [],
    tags: [],
    images: { large: '', common: '', medium: '', small: '', grid: '' },
    showIdPicker: '',
    episodeType: 'main',
    sort: 0,
    ep: 0,
    airdate: '',
    duration: null,
    durationText: '',
  }
}

const form = reactive<EditorState>(emptyState())

const definition = computed(() => RESOURCES[props.resource])
const isNovel = computed(() => props.resource === 'novel')
const isMedia = computed(() => props.resource === 'movie' || props.resource === 'show')
const isEpisode = computed(() => props.resource === 'episode')
const isCollection = computed(() => definition.value.collection)
const title = computed(() => `${props.initial ? t('edit') : t('addNew', { name: t(resourceLabelKey(props.resource)) })}`)

const editorEl = ref<HTMLElement>()
let returnFocus: HTMLElement | null = null

onMounted(() => {
  returnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
  const candidates = editorEl.value?.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>(
    'input, textarea',
  )
  const firstField = [...(candidates ?? [])].find(
    (el) =>
      !el.disabled &&
      el.type !== 'checkbox' &&
      !el.closest('.searchable-select, .language-multi-select'),
  )
  firstField?.focus()
  void loadProviderRegistry()
})

onBeforeUnmount(() => {
  returnFocus?.focus()
})

function onDialogKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    if (
      event.target instanceof HTMLElement &&
      event.target.closest('.searchable-select, .language-multi-select')
    ) {
      return
    }
    event.preventDefault()
    emit('cancel')
    return
  }
  if (event.key !== 'Tab' || !editorEl.value) return
  const focusable = [
    ...editorEl.value.querySelectorAll<HTMLElement>(
      'button:not([disabled]), input:not([disabled]):not([type="hidden"]), textarea:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])',
    ),
  ].filter((el) => el.offsetParent !== null)
  if (focusable.length === 0) return
  const first = focusable[0]!
  const last = focusable[focusable.length - 1]!
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault()
    last.focus()
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault()
    first.focus()
  }
}

watch(
  () => [props.resource, props.initial, props.defaultShowId] as const,
  () => {
    Object.assign(form, emptyState())
    formError.value = ''
    if (!props.initial) {
      if (props.defaultShowId) form.showIdPicker = String(props.defaultShowId)
      return
    }

    form.id = props.initial.id
    if (props.resource === 'novel') {
      const novel = props.initial as Novel
      form.year = novel.year
      form.nsfw = novel.nsfw
      form.originalText = novel.title.original.text
      form.originalLanguage = novel.title.original.language
      form.translations = clone(novel.title.translations)
      form.summaryText = novel.summary?.original.text ?? ''
      form.summaryLanguage = novel.summary?.original.language ?? 'und'
      form.summaryTranslations = clone(novel.summary?.translations ?? [])
      form.authors = clone(novel.authors)
      form.platforms = clone(novel.platforms)
      form.novelDownloads = clone(novel.downloads)
      return
    }
    if (props.resource === 'movie' || props.resource === 'show') {
      const media = props.initial as Media
      form.year = media.year
      form.nsfw = media.nsfw
      form.originalText = media.title.original.text
      form.originalLanguage = media.title.original.language
      form.translations = clone(media.title.translations)
      form.languages = clone(media.languages)
      form.platform = media.platform ?? ''
      form.date = media.date ?? ''
      form.summaryText = media.summary?.original.text ?? ''
      form.summaryLanguage = media.summary?.original.language ?? 'und'
      form.summaryTranslations = clone(media.summary?.translations ?? [])
      form.tags = clone(media.tags)
      form.images = clone(media.images) ?? {
        large: '',
        common: '',
        medium: '',
        small: '',
        grid: '',
      }
      form.metadataSources = clone(media.metadata_sources)
      form.mediaDownloads = clone(media.downloads)
      return
    }
    if (props.resource === 'episode') {
      const episode = props.initial as Episode
      form.showIdPicker = String(episode.show_id)
      form.nsfw = episode.nsfw
      form.originalText = episode.title.original.text
      form.originalLanguage = episode.title.original.language
      form.translations = clone(episode.title.translations)
      form.episodeType = episode.type
      form.sort = episode.sort
      form.ep = episode.ep
      form.airdate = episode.airdate ?? ''
      form.duration = episode.duration
      form.durationText = episode.duration != null ? formatDuration(episode.duration) : ''
      form.summaryText = episode.summary?.original.text ?? ''
      form.summaryLanguage = episode.summary?.original.language ?? 'und'
      form.summaryTranslations = clone(episode.summary?.translations ?? [])
      form.mediaDownloads = clone(episode.downloads)
      return
    }

    const collection = props.initial as NovelCollection | MovieCollection | ShowCollection
    form.nsfw = collection.nsfw
    form.originalText = collection.title.original.text
    form.originalLanguage = collection.title.original.language
    form.translations = clone(collection.title.translations)
    form.summaryText = collection.summary?.original.text ?? ''
    form.summaryLanguage = collection.summary?.original.language ?? 'und'
    form.summaryTranslations = clone(collection.summary?.translations ?? [])
    let groups: Record<string, number[]>
    if (props.resource === 'novelCollection') {
      groups = (collection as NovelCollection).volumes
    } else if (props.resource === 'movieCollection') {
      groups = (collection as MovieCollection).installments
    } else {
      groups = (collection as ShowCollection).seasons
    }
    form.groups = Object.entries(groups)
      .sort(([left], [right]) => Number(left) - Number(right))
      .map(([number, ids]) => ({ number, ids: [...ids], picker: '' }))
  },
  { immediate: true },
)

function removeAt<T>(items: T[], index: number) {
  items.splice(index, 1)
}

function availableMembers(group: CollectionGroupEditor) {
  return props.members.filter((member) => !group.ids.includes(member.id))
}

function addGroupMember(group: CollectionGroupEditor) {
  const id = Number(group.picker)
  if (!id || group.ids.includes(id)) return
  group.ids.push(id)
  group.picker = ''
}

function moveGroupMember(group: CollectionGroupEditor, index: number, offset: -1 | 1) {
  const target = index + offset
  if (target < 0 || target >= group.ids.length) return
  const [id] = group.ids.splice(index, 1)
  if (id) group.ids.splice(target, 0, id)
}

function optional(value: string | null): string | null {
  return value?.trim() || null
}

function nonEmpty(values: string[]): string[] {
  return values.map((value) => value.trim()).filter(Boolean)
}

function commonFields() {
  return {
    ...(form.id ? { id: form.id } : {}),
  }
}

function titlePayload(text: string, language: string, translations: Translation[]) {
  return {
    original: { text: text.trim(), language: language.trim() },
    translations: translations
      .filter((translation) => translation.text.trim() || translation.language.trim())
      .map((translation) => ({
        text: translation.text.trim(),
        language: translation.language.trim(),
      })),
  }
}

function summaryPayload() {
  return form.summaryText.trim()
    ? titlePayload(form.summaryText, form.summaryLanguage, form.summaryTranslations)
    : null
}

function optionalImages(): Images | null {
  const images = {
    large: optional(form.images.large),
    common: optional(form.images.common),
    medium: optional(form.images.medium),
    small: optional(form.images.small),
    grid: optional(form.images.grid),
  }
  return images.large || images.common || images.medium || images.small || images.grid
    ? images
    : null
}

function mediaDownloadsPayload() {
  return form.mediaDownloads.map((download) => ({
    type: download.type.trim(),
    url: download.url.trim(),
    status: download.status,
    audio_languages: nonEmpty(download.audio_languages),
    subtitle_languages: nonEmpty(download.subtitle_languages),
    label: optional(download.label),
    note: optional(download.note),
  }))
}

const translatingIndex = ref(-1)

// 从数据源导入
const importOpen = ref(false)
const importKeyword = ref('')
const importSearching = ref(false)
const importSearched = ref(false)
const importResults = ref<MetadataCandidate[]>([])
const importUseId = ref(false)
const importById = ref(false)
/** 注册表（GET /api/providers）：来源选择按分类取启用中的元数据 provider。 */
const registeredProviders = ref<RegisteredProvider[]>([])
const providersLoading = ref(false)
const providersError = ref('')
const importProviders = computed(() => {
  const registered = registeredProviders.value
  const category: MetadataCategoryId | null =
    props.resource === 'novel'
      ? 'novels'
      : props.resource === 'movie'
        ? 'movies'
        : props.resource === 'show'
          ? 'shows'
          : null
  const enabledIds = new Set(
    category
      ? enabledMetadataProviders(category).map((provider) => provider.id)
      : METADATA_CATEGORY_IDS.flatMap((id) => enabledMetadataProviders(id)).map(
          (provider) => provider.id,
        ),
  )
  return registered.filter((provider) => enabledIds.has(provider.id))
})
async function loadProviderRegistry() {
  providersLoading.value = true
  providersError.value = ''
  try {
    registeredProviders.value = await loadProviders()
  } catch (error) {
    providersError.value = error instanceof Error ? error.message : String(error)
  } finally {
    providersLoading.value = false
  }
}
const importProviderId = ref('')
watch(
  importProviders,
  (providers) => {
    if (!providers.some((provider) => provider.id === importProviderId.value)) {
      importProviderId.value = providers[0]?.id ?? ''
    }
  },
  { immediate: true },
)

function setImportMode(byId: boolean) {
	if (importById.value === byId) return
	importById.value = byId
	importKeyword.value = ''
	importResults.value = []
	importSearched.value = false
}

async function searchImport() {
	const provider = importProviders.value.find((entry) => entry.id === importProviderId.value)
	if (!provider) {
		toast.error(t('importNoProvider'))
		return
	}
	const keyword = importKeyword.value.trim()
	if (!keyword) return
	importSearching.value = true
	importSearched.value = true
	importResults.value = []
	formError.value = ''
	try {
		importResults.value = importById.value
			? await searchMetadata(provider.id, '', provider, keyword)
			: await searchMetadata(provider.id, keyword, provider)
	} catch (error) {
		toast.error(error instanceof Error ? error.message : String(error))
	} finally {
		importSearching.value = false
	}
}

function applyImport(item: MetadataCandidate) {
  form.originalText = item.title
  form.originalLanguage = importProviderId.value === 'bangumi' ? 'ja' : 'und'
  form.translations = item.title_cn ? [{ text: item.title_cn, language: 'zh-Hans' }] : []
  if (item.summary) {
    form.summaryText = item.summary
    form.summaryLanguage = importProviderId.value === 'bangumi' ? 'ja' : 'und'
  }
  if (item.date) {
    const parsedYear = Number(item.date.slice(0, 4))
    form.year = Number.isInteger(parsedYear) && parsedYear >= 1 ? parsedYear : null
  }
  // 勾选「记录来源 ID」时，把数据源的 provider + id 写入元数据来源
  if (importUseId.value) {
    const provider = importProviderId.value
    const existing = form.metadataSources.find((source) => source.provider.trim() === provider)
    if (existing) {
      existing.id = item.source_id
      if (item.url) existing.url = item.url
    } else {
      form.metadataSources.push({ provider, id: item.source_id, url: item.url ?? '' })
    }
  }
  importOpen.value = false
  importKeyword.value = ''
  importResults.value = []
  importSearched.value = false
  importUseId.value = false
}

async function translateFor(kind: 'title' | 'summary', index: number) {
  const source = kind === 'title' ? form.originalText : form.summaryText
  const sourceLanguage = kind === 'title' ? form.originalLanguage : form.summaryLanguage
  const translation =
    kind === 'title' ? form.translations[index] : form.summaryTranslations[index]
  if (!translation) return
  if (!source.trim()) {
    formError.value = t('formFillOriginal')
    return
  }
  if (!translation.language.trim()) {
    formError.value = t('formFillTargetLang')
    return
  }
  translatingIndex.value = index
  formError.value = ''
  try {
    translation.text = await translateText(
      source.trim(),
      translation.language,
      undefined,
      sourceLanguage,
    )
  } catch (error) {
    formError.value = error instanceof Error ? error.message : String(error)
  } finally {
    translatingIndex.value = -1
  }
}

function submit() {
  formError.value = ''
  if (form.year !== null && (!Number.isInteger(form.year) || form.year < 1 || form.year > 9999)) {
    formError.value = t('formYearRange')
    return
  }

  if (isNovel.value) {
    const authors = nonEmpty(form.authors)
    if (!form.originalText.trim() || !form.originalLanguage.trim()) {
      formError.value = t('formFillTitle')
      return
    }
    if (authors.length === 0) {
      formError.value = t('formAtLeastOneAuthor')
      return
    }
    emit('submit', {
      ...commonFields(),
      title: titlePayload(form.originalText, form.originalLanguage, form.translations),
      nsfw: form.nsfw,
      year: form.year,
      authors,
      platforms: form.platforms
        .filter((platform) => platform.name.trim())
        .map((platform) => ({
          name: platform.name.trim(),
          url: optional(platform.url),
        })),
      summary: summaryPayload(),
      downloads: form.novelDownloads.map((download) => ({
        type: download.type.trim(),
        url: download.url.trim(),
        status: download.status,
        label: optional(download.label),
        format: optional(download.format),
        note: optional(download.note),
      })),
    })
    return
  }

  if (isMedia.value) {
    if (!form.originalText.trim() || !form.originalLanguage.trim()) {
      formError.value = t('formFillTitle')
      return
    }
    emit('submit', {
      ...commonFields(),
      title: titlePayload(form.originalText, form.originalLanguage, form.translations),
      nsfw: form.nsfw,
      year: form.year,
      languages: nonEmpty(form.languages),
      platform: optional(form.platform),
      date: optional(form.date),
      summary: summaryPayload(),
      images: optionalImages(),
      tags: nonEmpty(form.tags),
      metadata_sources: form.metadataSources.map((source) => ({
        provider: source.provider.trim(),
        id: source.id.trim(),
        url: optional(source.url),
      })),
      downloads: mediaDownloadsPayload(),
    })
    return
  }

  if (isEpisode.value) {
    if (!form.originalText.trim() || !form.originalLanguage.trim()) {
      formError.value = t('formFillTitle')
      return
    }
    const showId = Number(form.showIdPicker)
    const duration = parseDuration(form.durationText)
    if (form.durationText.trim() && duration == null) {
      formError.value = t('formDurationFormat')
      return
    }
    if (!showId) {
      formError.value = t('formSelectShowRequired')
      return
    }
    emit('submit', {
      ...commonFields(),
      show_id: showId,
      title: titlePayload(form.originalText, form.originalLanguage, form.translations),
      nsfw: form.nsfw,
      type: form.episodeType,
      sort: form.sort,
      ep: form.ep,
      airdate: optional(form.airdate),
      duration,
      summary: summaryPayload(),
      downloads: mediaDownloadsPayload(),
    })
    return
  }

  if (!form.originalText.trim() || !form.originalLanguage.trim()) {
    formError.value = t('formFillCollectionTitle')
    return
  }
  const numberedGroups: Record<string, number[]> = {}
  const usedIds = new Set<number>()
  for (const group of form.groups) {
    if (!/^(0|[1-9][0-9]*)$/.test(group.number)) {
      formError.value = `${definition.value.groupLabel}必须是无前导零的非负整数。`
      return
    }
    if (group.ids.length === 0) {
      formError.value = `${definition.value.groupLabel} ${group.number} 至少需要一个成员。`
      return
    }
    if (numberedGroups[group.number]) {
      formError.value = `${definition.value.groupLabel} ${group.number} 重复。`
      return
    }
    for (const id of group.ids) {
      if (usedIds.has(id)) {
        formError.value = `成员 ${id} 在集合中重复。`
        return
      }
      usedIds.add(id)
    }
    numberedGroups[group.number] = [...group.ids]
  }
  const collectionPayload = {
    ...commonFields(),
    title: titlePayload(form.originalText, form.originalLanguage, form.translations),
    nsfw: form.nsfw,
    summary: summaryPayload(),
  }
  if (props.resource === 'novelCollection') {
    emit('submit', { ...collectionPayload, volumes: numberedGroups })
  } else if (props.resource === 'movieCollection') {
    emit('submit', { ...collectionPayload, installments: numberedGroups })
  } else {
    emit('submit', { ...collectionPayload, seasons: numberedGroups })
  }
}
</script>

<template>
  <div class="modal-backdrop" @mousedown.self="emit('cancel')">
    <section
      ref="editorEl"
      class="editor"
      role="dialog"
      aria-modal="true"
      :aria-label="title"
      @keydown="onDialogKeydown"
    >
      <header class="editor__header">
        <div>
          <p class="eyebrow">{{ definition.label }}</p>
          <h2>{{ title }}</h2>
        </div>
        <button class="icon-button" type="button" :aria-label="t('formCloseEditor')" @click="emit('cancel')">
          <LuX aria-hidden="true" />
        </button>
      </header>

      <form class="editor__body" @submit.prevent="submit">
        <div v-if="form.id" class="identity-row">
          <span>{{ t('formItemId') }}</span>
          <code>{{ form.id }}</code>
          <small>{{ t('formIdStable') }}</small>
        </div>

        <div class="import-panel">
          <button
            type="button"
            class="text-button"
            @click="importOpen = !importOpen"
          >
            <LuDownload aria-hidden="true" /> {{ t('importFromSource') }}
          </button>
          <div v-if="importOpen" class="import-body">
            <p class="import-hint">{{ t('importHint') }}</p>
            <p v-if="providersLoading" class="empty-inline">{{ t('loading') }}</p>
            <p v-else-if="providersError" class="empty-inline">
              {{ t('settingsProvidersFailed', { message: providersError }) }}
            </p>
            <div class="import-options">
              <div class="import-mode" role="group">
                <button
                  type="button"
                  :class="{ active: !importById }"
                  @click="setImportMode(false)"
                >
                  {{ t('importKeywordMode') }}
                </button>
                <button
                  type="button"
                  :class="{ active: importById }"
                  @click="setImportMode(true)"
                >
                  {{ t('importIdMode') }}
                </button>
              </div>
              <label v-if="isMedia" class="import-use-id">
                <input v-model="importUseId" type="checkbox" />
                <span>{{ t('importUseSourceId') }}</span>
              </label>
            </div>
            <div class="import-controls">
              <SearchableSelect
                v-if="importProviders.length"
                v-model="importProviderId"
                :options="importProviders.map((provider) => ({ value: provider.id, label: provider.name }))"
                :label="t('settingsDataSource')"
              />
              <input
                v-model="importKeyword"
                :placeholder="importById ? t('importIdPlaceholder') : t('importSearchPlaceholder')"
                @keydown.enter.prevent="searchImport"
              />
              <button
                type="button"
                class="import-search-btn"
                :disabled="importSearching"
                @click="searchImport"
              >
                {{ importSearching ? '…' : t('importSearch') }}
              </button>
            </div>
            <div v-if="importResults.length" class="import-results">
              <button
                v-for="item in importResults"
                :key="item.source_id"
                type="button"
                class="import-result"
                @click="applyImport(item)"
              >
                <img v-if="item.image" :src="item.image" alt="" />
                <span>
                  <strong>{{ item.title_cn || item.title }}</strong>
                  <small>{{ item.date ?? '' }}</small>
                </span>
                <em>{{ t('importApply') }}</em>
              </button>
            </div>
            <p v-else-if="importSearched && !importSearching" class="empty-inline">
              {{ t('importEmpty') }}
            </p>
          </div>
        </div>

        <section v-if="isNovel" class="form-section">
          <div class="section-heading">
            <div>
              <span>01</span>
              <h3>{{ t('basicInfo') }}</h3>
            </div>
          </div>
          <div class="field-grid">
            <label class="field field--wide"
              ><span>{{ t('formOriginalTitle') }}</span
              ><input v-model="form.originalText" required placeholder="准确书名"
            /></label>
            <label class="field">
              <span>{{ t('formTitleLang') }}</span>
              <SearchableSelect
                v-model="form.originalLanguage"
                :options="LANGUAGE_OPTIONS"
                :label="t('formTitleLang')"
                searchable
                allow-custom
              />
            </label>
            <div class="field">
              <span>{{ t('year') }}</span>
              <span class="year-control">
                <input
                  v-model.number="form.year"
                  type="number"
                  min="1"
                  max="9999"
                  :disabled="form.year === null"
                />
                <label class="year-control__unknown">
                  <input
                    type="checkbox"
                    :checked="form.year === null"
                    @change="form.year = form.year === null ? 2000 : null"
                  />
                  <span>{{ t('statusUnknown') }}</span>
                </label>
              </span>
            </div>
            <div class="field">
              <span>{{ t('formNsfw') }}</span>
              <label class="nsfw-toggle">
                <input v-model="form.nsfw" type="checkbox" />
                <span>{{ t('formNsfwMark') }}</span>
              </label>
            </div>
          </div>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>{{ t('formTranslations') }}</h4>
              <button
                type="button"
                class="text-button"
                @click="form.translations.push({ text: '', language: 'zh-Hans' })"
              >
                <LuPlus aria-hidden="true" /> 添加译名
              </button>
            </div>
            <div
              v-for="(translation, index) in form.translations"
              :key="index"
              class="inline-row inline-row--translation"
            >
              <input v-model="translation.text" placeholder="译名" />
              <SearchableSelect
                v-model="translation.language"
                :options="LANGUAGE_OPTIONS"
                :label="t('formTranslationLang')"
                searchable
                allow-custom
              />
              <button
                type="button"
                class="translate-button"
                :disabled="translatingIndex === index"
                @click="translateFor('title', index)"
              >
                翻译
              </button>
              <button type="button" class="danger-icon" @click="removeAt(form.translations, index)">
                <LuX aria-hidden="true" />
              </button>
            </div>
          </div>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>{{ t('formAuthor') }}</h4>
              <button type="button" class="text-button" @click="form.authors.push('')">
                <LuPlus aria-hidden="true" /> {{ t('formAddAuthor') }}
              </button>
            </div>
            <div v-for="(_, index) in form.authors" :key="index" class="inline-row">
              <input v-model="form.authors[index]" placeholder="作者姓名" />
              <button
                type="button"
                class="danger-icon"
                :aria-label="t('formDeleteAuthor')"
                :disabled="form.authors.length === 1"
                @click="removeAt(form.authors, index)"
              >
                <LuX aria-hidden="true" />
              </button>
            </div>
          </div>
        </section>

        <section v-if="isNovel" class="form-section">
          <div class="section-heading">
            <div>
              <span>02</span>
              <h3>{{ t('summary') }}</h3>
            </div>
            <label class="heading-field">
              <span>{{ t('formSummaryLang') }}</span>
              <SearchableSelect
                v-model="form.summaryLanguage"
                :options="LANGUAGE_OPTIONS"
                :label="t('formSummaryLang')"
                searchable
                allow-custom
              />
            </label>
          </div>
          <label class="field">
            <span>{{ t('formSummaryText') }}</span>
            <textarea v-model="form.summaryText" rows="4" placeholder="小说简介"></textarea>
          </label>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>{{ t('formSummaryTranslations') }}</h4>
              <button
                type="button"
                class="text-button"
                @click="form.summaryTranslations.push({ text: '', language: 'zh-Hans' })"
              >
                <LuPlus aria-hidden="true" /> 添加译名
              </button>
            </div>
            <div
              v-for="(translation, index) in form.summaryTranslations"
              :key="index"
              class="inline-row inline-row--translation inline-row--summary"
            >
              <textarea v-model="translation.text" rows="4" placeholder="译名"></textarea>
              <SearchableSelect
                v-model="translation.language"
                :options="LANGUAGE_OPTIONS"
                :label="t('formTitleLang')"
                searchable
                allow-custom
              />
              <button
                type="button"
                class="translate-button"
                :disabled="translatingIndex === index"
                @click="translateFor('summary', index)"
              >
                翻译
              </button>
              <button
                type="button"
                class="danger-icon"
                @click="removeAt(form.summaryTranslations, index)"
              >
                <LuX aria-hidden="true" />
              </button>
            </div>
          </div>
        </section>

        <section v-if="isNovel" class="form-section">
          <div class="section-heading">
            <div>
              <span>03</span>
              <h3>{{ t('formPlatformsSection') }}</h3>
            </div>
          </div>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>{{ t('formPlatforms') }}</h4>
              <button
                type="button"
                class="text-button"
                @click="form.platforms.push({ name: '', url: '' })"
              >
                <LuPlus aria-hidden="true" /> 添加平台
              </button>
            </div>
            <article v-for="(platform, index) in form.platforms" :key="index" class="sub-card">
              <div class="field-grid">
                <label class="field"
                  ><span>{{ t('formPlatformName') }}</span
                  ><input v-model="platform.name" placeholder="例如：起点中文网"
                /></label>
                <label class="field"
                  ><span>{{ t('formPlatformUrl') }}</span
                  ><input v-model="platform.url" placeholder="https://"
                /></label>
              </div>
              <button type="button" class="card-remove" @click="removeAt(form.platforms, index)">
                删除
              </button>
            </article>
          </div>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>{{ t('formDownloads') }}</h4>
              <button
                type="button"
                class="text-button"
                @click="form.novelDownloads.push(emptyNovelDownload())"
              >
                <LuPlus aria-hidden="true" /> 添加下载
              </button>
            </div>
            <article v-for="(download, index) in form.novelDownloads" :key="index" class="sub-card">
              <div class="field-grid field-grid--three">
                <label class="field"
                  ><span>{{ t('type') }}</span><input v-model="download.type" placeholder="tg / http" required
                /></label>
                <label class="field field--wide"
                  ><span>{{ t('formLink') }}</span
                  ><input v-model="download.url" placeholder="https:// 或 tg:" required
                /></label>
                <label class="field"
                  ><span>{{ t('formStatus') }}</span
                  ><SearchableSelect
                    v-model="download.status"
                    :options="linkStatusOptions"
                    :label="t('formStatus')"
                /></label>
                <label class="field"
                  ><span>{{ t('formTags') }}</span><input v-model="download.label" placeholder="EPUB"
                /></label>
                <label class="field"
                  ><span>{{ t('formFormat') }}</span><input v-model="download.format" placeholder="epub"
                /></label>
                <label class="field field--full"
                  ><span>{{ t('formNote') }}</span><input v-model="download.note"
                /></label>
              </div>
              <button
                type="button"
                class="card-remove"
                @click="removeAt(form.novelDownloads, index)"
              >
                删除
              </button>
            </article>
          </div>
        </section>

        <section v-if="isMedia" class="form-section">
          <div class="section-heading">
            <div>
              <span>01</span>
              <h3>{{ t('formTitleYear') }}</h3>
            </div>
          </div>
          <div class="field-grid">
            <label class="field field--wide"
              ><span>{{ t('formOriginalTitle') }}</span
              ><input v-model="form.originalText" required placeholder="作品原名"
            /></label>
            <label class="field">
              <span>{{ t('formTitleLang') }}</span>
              <SearchableSelect
                v-model="form.originalLanguage"
                :options="LANGUAGE_OPTIONS"
                :label="t('formTitleLang')"
                searchable
                allow-custom
              />
            </label>
            <div class="field">
              <span>{{ t('year') }}</span>
              <span class="year-control">
                <input
                  v-model.number="form.year"
                  type="number"
                  min="1"
                  max="9999"
                  :disabled="form.year === null"
                />
                <label class="year-control__unknown">
                  <input
                    type="checkbox"
                    :checked="form.year === null"
                    @change="form.year = form.year === null ? 2000 : null"
                  />
                  <span>{{ t('statusUnknown') }}</span>
                </label>
              </span>
            </div>
            <label class="field field--wide">
              <span>{{ t('workLanguages') }}</span>
              <LanguageMultiSelect v-model="form.languages" :label="t('workLanguages')" />
            </label>
            <label class="field">
              <span>{{ t('platform') }}</span>
              <input v-model="form.platform" placeholder="TV / Web / OVA" />
            </label>
            <label class="field">
              <span>{{ t('airDate') }}</span>
              <input v-model="form.date" placeholder="YYYY-MM-DD" />
            </label>
            <div class="field">
              <span>{{ t('formNsfw') }}</span>
              <label class="nsfw-toggle">
                <input v-model="form.nsfw" type="checkbox" />
                <span>{{ t('formNsfwMark') }}</span>
              </label>
            </div>
          </div>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>{{ t('formTranslations') }}</h4>
              <button
                type="button"
                class="text-button"
                @click="form.translations.push({ text: '', language: 'zh-Hans' })"
              >
                <LuPlus aria-hidden="true" /> 添加译名
              </button>
            </div>
            <div
              v-for="(translation, index) in form.translations"
              :key="index"
              class="inline-row inline-row--translation"
            >
              <input v-model="translation.text" placeholder="译名" />
              <SearchableSelect
                v-model="translation.language"
                :options="LANGUAGE_OPTIONS"
                :label="t('formTranslationLang')"
                searchable
                allow-custom
              />
              <button
                type="button"
                class="translate-button"
                :disabled="translatingIndex === index"
                @click="translateFor('title', index)"
              >
                翻译
              </button>
              <button type="button" class="danger-icon" @click="removeAt(form.translations, index)">
                <LuX aria-hidden="true" />
              </button>
            </div>
          </div>
        </section>

        <section v-if="isMedia" class="form-section">
          <div class="section-heading">
            <div>
              <span>02</span>
              <h3>{{ t('formSummaryCover') }}</h3>
            </div>
          </div>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>{{ t('summary') }}</h4>
              <label class="heading-field">
                <span>{{ t('formSummaryLang') }}</span>
                <SearchableSelect
                  v-model="form.summaryLanguage"
                  :options="LANGUAGE_OPTIONS"
                  :label="t('formSummaryLang')"
                  searchable
                  allow-custom
                />
              </label>
            </div>
            <label class="field">
              <span>{{ t('formSummaryText') }}</span>
              <textarea v-model="form.summaryText" rows="4" placeholder="作品简介"></textarea>
            </label>
            <div class="repeat-heading">
              <h4>{{ t('formSummaryTranslations') }}</h4>
              <button
                type="button"
                class="text-button"
                @click="form.summaryTranslations.push({ text: '', language: 'zh-Hans' })"
              >
                <LuPlus aria-hidden="true" /> 添加译名
              </button>
            </div>
            <div
              v-for="(translation, index) in form.summaryTranslations"
              :key="index"
              class="inline-row inline-row--translation inline-row--summary"
            >
              <textarea v-model="translation.text" rows="4" placeholder="译名"></textarea>
              <SearchableSelect
                v-model="translation.language"
                :options="LANGUAGE_OPTIONS"
                :label="t('formTitleLang')"
                searchable
                allow-custom
              />
              <button
                type="button"
                class="translate-button"
                :disabled="translatingIndex === index"
                @click="translateFor('summary', index)"
              >
                翻译
              </button>
              <button
                type="button"
                class="danger-icon"
                @click="removeAt(form.summaryTranslations, index)"
              >
                <LuX aria-hidden="true" />
              </button>
            </div>
          </div>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>封面图片</h4>
            </div>
            <div class="field-grid">
              <label class="field"
                ><span>大图</span><input v-model="form.images.large" placeholder="https://"
              /></label>
              <label class="field"
                ><span>中图</span><input v-model="form.images.medium" placeholder="https://"
              /></label>
              <label class="field"
                ><span>小图</span><input v-model="form.images.small" placeholder="https://"
              /></label>
              <label class="field"
                ><span>通用</span><input v-model="form.images.common" placeholder="https://"
              /></label>
              <label class="field"
                ><span>网格</span><input v-model="form.images.grid" placeholder="https://"
              /></label>
            </div>
          </div>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>{{ t('formTags') }}</h4>
              <button type="button" class="text-button" @click="form.tags.push('')">
                <LuPlus aria-hidden="true" /> {{ t('formAddTag') }}
              </button>
            </div>
            <div v-for="(tag, index) in form.tags" :key="index" class="inline-row">
              <input v-model="form.tags[index]" placeholder="标签" />
              <button type="button" class="danger-icon" @click="removeAt(form.tags, index)">
                <LuX aria-hidden="true" />
              </button>
            </div>
          </div>
        </section>

        <section v-if="isMedia" class="form-section">
          <div class="section-heading">
            <div>
              <span>03</span>
              <h3>{{ t('metadataSources') }}</h3>
            </div>
          </div>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>来源列表</h4>
              <button
                type="button"
                class="text-button"
                @click="form.metadataSources.push({ provider: '', id: '', url: '' })"
              >
                <LuPlus aria-hidden="true" /> 添加来源
              </button>
            </div>
            <article v-for="(source, index) in form.metadataSources" :key="index" class="sub-card">
              <div class="field-grid field-grid--three">
                <label class="field field--full"
                  ><span>{{ t('formProvider') }}</span><input v-model="source.provider" placeholder="imdb" required
                /></label>
                <label class="field field--full"
                  ><span>{{ t('formSourceId') }}</span><input v-model="source.id" required
                /></label>
                <label class="field field--full"
                  ><span>{{ t('formSourceUrl') }}</span><input v-model="source.url" placeholder="https://"
                /></label>
              </div>
              <button
                type="button"
                class="card-remove"
                @click="removeAt(form.metadataSources, index)"
              >
                删除
              </button>
            </article>
          </div>
        </section>

        <section v-if="isEpisode" class="form-section">
          <div class="section-heading">
            <div>
              <span>01</span>
              <h3>{{ t('episodeInfo') }}</h3>
            </div>
          </div>
          <div class="field-grid">
            <label class="field field--wide">
              <span>{{ t('formShow') }}</span>
              <SearchableSelect
                v-model="form.showIdPicker"
                :options="[
                  { value: '', label: t('formSelectEpisode') },
                  ...props.members.map((member) => ({
                    value: String(member.id),
                    label: `${localizeTitle(member.title)} · ${member.id}`,
                  })),
                ]"
                :label="t('formShow')"
                searchable
              />
            </label>
            <label class="field field--wide"
              ><span>{{ t('formOriginalTitle') }}</span
              ><input v-model="form.originalText" required placeholder="集标题"
            /></label>
            <label class="field">
              <span>{{ t('formTitleLang') }}</span>
              <SearchableSelect
                v-model="form.originalLanguage"
                :options="LANGUAGE_OPTIONS"
                :label="t('formTitleLang')"
                searchable
                allow-custom
              />
            </label>
            <label class="field">
              <span>类型</span>
              <SearchableSelect
                v-model="form.episodeType"
                :options="[
                  { value: 'main', label: t('formMain') },
                  { value: 'special', label: t('formSpecial') },
                  { value: 'op', label: t('formOp') },
                  { value: 'ed', label: t('formEd') },
                  { value: 'pv', label: t('formPv') },
                  { value: 'mad', label: 'MAD' },
                  { value: 'other', label: t('formOther') },
                ]"
                :label="t('formEpisodeType')"
              />
            </label>
            <label class="field"
              ><span>{{ t('sort') }}</span><input v-model.number="form.sort" type="number" min="0" step="0.5"
            /></label>
            <label class="field"
              ><span>{{ t('episodeNumber') }}</span><input v-model.number="form.ep" type="number" min="0"
            /></label>
            <label class="field"
              ><span>{{ t('airDate') }}</span><input v-model="form.airdate" placeholder="YYYY-MM-DD"
            /></label>
            <label class="field"
              ><span>{{ t('duration') }}</span><input v-model="form.durationText" placeholder="时:分:秒 如 00:16:56"
            /></label>
            <div class="field">
              <span>{{ t('formNsfw') }}</span>
              <label class="nsfw-toggle">
                <input v-model="form.nsfw" type="checkbox" />
                <span>{{ t('formNsfwMark') }}</span>
              </label>
            </div>
          </div>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>{{ t('formTranslations') }}</h4>
              <button
                type="button"
                class="text-button"
                @click="form.translations.push({ text: '', language: 'zh-Hans' })"
              >
                <LuPlus aria-hidden="true" /> 添加译名
              </button>
            </div>
            <div
              v-for="(translation, index) in form.translations"
              :key="index"
              class="inline-row inline-row--translation"
            >
              <input v-model="translation.text" placeholder="译名" />
              <SearchableSelect
                v-model="translation.language"
                :options="LANGUAGE_OPTIONS"
                :label="t('formTranslationLang')"
                searchable
                allow-custom
              />
              <button
                type="button"
                class="translate-button"
                :disabled="translatingIndex === index"
                @click="translateFor('title', index)"
              >
                翻译
              </button>
              <button type="button" class="danger-icon" @click="removeAt(form.translations, index)">
                <LuX aria-hidden="true" />
              </button>
            </div>
          </div>
        </section>

        <section v-if="isEpisode" class="form-section">
          <div class="section-heading">
            <div>
              <span>02</span>
              <h3>{{ t('summary') }}</h3>
            </div>
            <label class="heading-field">
              <span>{{ t('formSummaryLang') }}</span>
              <SearchableSelect
                v-model="form.summaryLanguage"
                :options="LANGUAGE_OPTIONS"
                :label="t('formSummaryLang')"
                searchable
                allow-custom
              />
            </label>
          </div>
          <label class="field">
            <span>{{ t('formSummaryText') }}</span>
            <textarea v-model="form.summaryText" rows="4" placeholder="本集简介"></textarea>
          </label>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>{{ t('formSummaryTranslations') }}</h4>
              <button
                type="button"
                class="text-button"
                @click="form.summaryTranslations.push({ text: '', language: 'zh-Hans' })"
              >
                <LuPlus aria-hidden="true" /> 添加译名
              </button>
            </div>
            <div
              v-for="(translation, index) in form.summaryTranslations"
              :key="index"
              class="inline-row inline-row--translation inline-row--summary"
            >
              <textarea v-model="translation.text" rows="4" placeholder="译名"></textarea>
              <SearchableSelect
                v-model="translation.language"
                :options="LANGUAGE_OPTIONS"
                :label="t('formTitleLang')"
                searchable
                allow-custom
              />
              <button
                type="button"
                class="translate-button"
                :disabled="translatingIndex === index"
                @click="translateFor('summary', index)"
              >
                翻译
              </button>
              <button
                type="button"
                class="danger-icon"
                @click="removeAt(form.summaryTranslations, index)"
              >
                <LuX aria-hidden="true" />
              </button>
            </div>
          </div>
        </section>

        <section v-if="isMedia || isEpisode" class="form-section">
          <div class="section-heading">
            <div>
              <span>{{ isEpisode ? '03' : '04' }}</span>
              <h3>下载链接</h3>
            </div>
            <button
              type="button"
              class="text-button"
              @click="form.mediaDownloads.push(emptyMediaDownload())"
            >
              <LuPlus aria-hidden="true" /> 添加下载
            </button>
          </div>
          <article v-for="(download, index) in form.mediaDownloads" :key="index" class="sub-card">
            <div class="field-grid field-grid--three">
              <label class="field"
                ><span>{{ t('type') }}</span><input v-model="download.type" placeholder="bt / tg" required
              /></label>
              <label class="field field--wide"
                ><span>{{ t('formLink') }}</span><input v-model="download.url" required
              /></label>
              <label class="field"
                ><span>{{ t('formStatus') }}</span
                ><SearchableSelect
                  v-model="download.status"
                  :options="linkStatusOptions"
                  :label="t('formStatus')"
              /></label>
              <label class="field"
                ><span>{{ t('formTags') }}</span><input v-model="download.label" placeholder="1080p BluRay"
              /></label>
              <label class="field">
                <span>{{ t('formAudioLangs') }}</span>
                <LanguageMultiSelect v-model="download.audio_languages" :label="t('formAudioLangs')" />
              </label>
              <label class="field">
                <span>{{ t('formSubtitleLangs') }}</span>
                <LanguageMultiSelect v-model="download.subtitle_languages" :label="t('formSubtitleLangs')" />
              </label>
              <label class="field field--wide"
                ><span>{{ t('formNote') }}</span><input v-model="download.note"
              /></label>
            </div>
            <button type="button" class="card-remove" @click="removeAt(form.mediaDownloads, index)">
              删除
            </button>
          </article>
        </section>

        <section v-if="isCollection" class="form-section">
          <div class="section-heading">
            <div>
              <span>01</span>
              <h3>{{ t('formCollectionInfo') }}</h3>
            </div>
          </div>
          <div class="field-grid">
            <label class="field field--wide"
              ><span>{{ t('formOriginalTitle') }}</span
              ><input v-model="form.originalText" required placeholder="集合名称"
            /></label>
            <label class="field">
              <span>{{ t('formTitleLang') }}</span>
              <SearchableSelect
                v-model="form.originalLanguage"
                :options="LANGUAGE_OPTIONS"
                :label="t('formTitleLang')"
                searchable
                allow-custom
              />
            </label>
            <div class="field">
              <span>{{ t('formNsfw') }}</span>
              <label class="nsfw-toggle">
                <input v-model="form.nsfw" type="checkbox" />
                <span>{{ t('formNsfwMark') }}</span>
              </label>
            </div>
          </div>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>{{ t('formTranslations') }}</h4>
              <button
                type="button"
                class="text-button"
                @click="form.translations.push({ text: '', language: 'zh-Hans' })"
              >
                <LuPlus aria-hidden="true" /> 添加译名
              </button>
            </div>
            <div
              v-for="(translation, index) in form.translations"
              :key="index"
              class="inline-row inline-row--translation"
            >
              <input v-model="translation.text" placeholder="译名" />
              <SearchableSelect
                v-model="translation.language"
                :options="LANGUAGE_OPTIONS"
                :label="t('formTranslationLang')"
                searchable
                allow-custom
              />
              <button
                type="button"
                class="translate-button"
                :disabled="translatingIndex === index"
                @click="translateFor('title', index)"
              >
                翻译
              </button>
              <button type="button" class="danger-icon" @click="removeAt(form.translations, index)">
                <LuX aria-hidden="true" />
              </button>
            </div>
          </div>
          <div class="repeat-block">
            <div class="repeat-heading">
              <h4>{{ t('summary') }}</h4>
              <label class="heading-field">
                <span>{{ t('formSummaryLang') }}</span>
                <SearchableSelect
                  v-model="form.summaryLanguage"
                  :options="LANGUAGE_OPTIONS"
                  :label="t('formSummaryLang')"
                  searchable
                  allow-custom
                />
              </label>
            </div>
            <label class="field">
              <span>{{ t('formSummaryText') }}</span>
              <textarea v-model="form.summaryText" rows="3" placeholder="集合简介"></textarea>
            </label>
          </div>
        </section>

        <section v-if="isCollection" class="form-section">
          <div class="section-heading">
            <div>
              <span>02</span>
              <h3>{{ t('formOrderedMembers') }}</h3>
            </div>
            <button
              type="button"
              class="text-button"
              @click="
                form.groups.push({ number: String(form.groups.length + 1), ids: [], picker: '' })
              "
            >
              <LuPlus aria-hidden="true" /> 添加{{ definition.groupLabel }}
            </button>
          </div>
          <article v-for="(group, groupIndex) in form.groups" :key="groupIndex" class="group-card">
            <div class="group-card__header">
              <label class="field field--number"
                ><span>{{ definition.groupLabel }}</span
                ><input v-model="group.number" inputmode="numeric"
              /></label>
              <button type="button" class="card-remove" @click="removeAt(form.groups, groupIndex)">
                删除本组
              </button>
            </div>
            <ol v-if="group.ids.length" class="member-list">
              <li v-for="(id, memberIndex) in group.ids" :key="id">
                <span class="member-order">{{ memberIndex + 1 }}</span>
                <div>
                  <strong>{{
                    localizeTitle(members.find((member) => member.id === id)?.title) || t('formUnknownItem')
                  }}</strong
                  ><code>{{ id }}</code>
                </div>
                <div class="member-actions">
                  <button
                    type="button"
                    :disabled="memberIndex === 0"
                    @click="moveGroupMember(group, memberIndex, -1)"
                  >
                    <LuArrowUp aria-hidden="true" />
                  </button>
                  <button
                    type="button"
                    :disabled="memberIndex === group.ids.length - 1"
                    @click="moveGroupMember(group, memberIndex, 1)"
                  >
                    <LuArrowDown aria-hidden="true" />
                  </button>
                  <button
                    type="button"
                    :aria-label="t('formRemoveMember')"
                    @click="removeAt(group.ids, memberIndex)"
                  >
                    <LuX aria-hidden="true" />
                  </button>
                </div>
              </li>
            </ol>
            <div class="member-picker">
              <SearchableSelect
                v-model="group.picker"
                :options="[
                  { value: '', label: t('formSelectMember') },
                  ...availableMembers(group).map((member) => ({
                    value: String(member.id),
                    label: `${localizeTitle(member.title)} · ${member.id}`,
                  })),
                ]"
                :label="t('formSelectMember')"
                searchable
              />
              <button
                type="button"
                class="secondary-button"
                :disabled="!group.picker"
                @click="addGroupMember(group)"
              >
                加入本组
              </button>
            </div>
          </article>
          <p v-if="members.length === 0" class="empty-note">
            当前没有可加入的成员，请先创建对应类型的条目。
          </p>
        </section>

        <p v-if="formError" class="form-error" role="alert">{{ formError }}</p>

        <footer class="editor__footer">
          <button type="button" class="secondary-button" @click="emit('cancel')">{{ t('cancel') }}</button>
          <button type="submit" class="primary-button tone-accent" :disabled="busy">
            {{ busy ? t('formSaving') : t('formSaveItem') }}
          </button>
        </footer>
      </form>
    </section>
  </div>
</template>

<style scoped>
.modal-backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: grid;
  place-items: center;
  padding: 24px;
  background: var(--overlay);
  backdrop-filter: blur(8px);
}
.editor {
  width: min(900px, 100%);
  max-height: calc(100vh - 48px);
  overflow: hidden;
  display: flex;
  flex-direction: column;
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 22px;
  box-shadow: 0 24px 80px var(--shadow);
}
.editor__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 22px 28px 18px;
  border-bottom: 1px solid var(--line);
}
.editor__header h2 {
  margin: 3px 0 0;
  font-family: var(--font-display);
  font-size: 27px;
  font-weight: 650;
}
.eyebrow {
  margin: 0;
  color: var(--muted);
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.14em;
}
.icon-button {
  width: 38px;
  height: 38px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 1px solid var(--control-border);
  border-radius: 50%;
  background: transparent;
  color: var(--ink);
  cursor: pointer;
}
.icon-button svg {
  width: 20px;
  height: 20px;
}
.editor__body {
  overflow-y: auto;
  padding: 0 28px 24px;
}
.identity-row {
  display: flex;
  gap: 12px;
  align-items: center;
  margin: 20px 0 0;
  padding: 12px 15px;
  border-radius: 10px;
  background: var(--surface-subtle);
  color: var(--text-secondary);
  font-size: 13px;
}
.identity-row code {
  color: var(--green-strong);
  font-weight: 700;
}
.identity-row small {
  margin-left: auto;
}
.form-section {
  padding: 26px 0 4px;
  border-bottom: 1px solid var(--line);
}
.form-section:last-of-type {
  border-bottom: 0;
}
.section-heading,
.repeat-heading,
.group-card__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}
.section-heading {
  margin-bottom: 20px;
}
.section-heading > div {
  display: flex;
  align-items: center;
  gap: 10px;
}
.heading-field {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
}
.heading-field > span {
  color: var(--text-secondary);
  font-size: 12px;
  font-weight: 700;
  white-space: nowrap;
}
.heading-field :deep(.searchable-select) {
  width: 168px;
}
.heading-field :deep(.searchable-select__control) {
  min-height: 42px;
}
.year-control {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 8px;
  min-width: 0;
}
.year-control__unknown {
  min-height: 42px;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 6px;
  color: var(--text-secondary);
  font-size: 12px;
  white-space: nowrap;
  cursor: pointer;
}
.year-control__unknown input {
  width: 15px;
  min-height: 15px;
  accent-color: var(--green);
}
.nsfw-toggle {
  min-height: 42px;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 6px;
  border: 1px solid var(--control-border);
  border-radius: 9px;
  background: var(--surface-strong);
  color: var(--text-secondary);
  font-size: 12px;
  white-space: nowrap;
  cursor: pointer;
}
.nsfw-toggle input {
  width: 15px;
  min-height: 15px;
  accent-color: var(--red);
}
.section-heading > div > span {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  border-radius: 50%;
  background: var(--green-soft);
  color: var(--green-strong);
  font-size: 11px;
  font-weight: 800;
}
h3,
h4 {
  margin: 0;
}
h3 {
  font-size: 18px;
}
h4 {
  font-size: 14px;
  color: var(--text-secondary);
}
.field-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 15px;
}
.field-grid--three {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}
.field--wide {
  grid-column: span 2;
}
.field--full {
  grid-column: 1 / -1;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 7px;
  min-width: 0;
}
.field > span {
  color: var(--text-secondary);
  font-size: 12px;
  font-weight: 700;
}
input {
  width: 100%;
  min-height: 42px;
  border: 1px solid var(--control-border);
  border-radius: 9px;
  padding: 9px 11px;
  background: var(--surface-strong);
  color: var(--ink);
  font: inherit;
  outline: none;
  transition:
    border-color 0.2s,
    box-shadow 0.2s;
}
input:focus,
textarea:focus {
  border-color: var(--green);
}
textarea {
  width: 100%;
  min-height: 42px;
  border: 1px solid var(--control-border);
  border-radius: 9px;
  padding: 9px 11px;
  background: var(--surface-strong);
  color: var(--ink);
  font: inherit;
  line-height: 1.6;
  outline: none;
  resize: vertical;
  transition:
    border-color 0.2s,
    box-shadow 0.2s;
}
.field :deep(.searchable-select__control),
.inline-row :deep(.searchable-select__control) {
  min-height: 42px;
}
.field :deep(.searchable-select input) {
  color: var(--ink);
  font-size: 13px;
}
input:disabled {
  background: var(--surface-subtle);
  color: var(--muted);
}
.repeat-block {
  margin-top: 20px;
}
.repeat-block > .repeat-heading:not(:first-child) {
  margin-top: 20px;
}
.repeat-heading {
  margin-bottom: 10px;
}
.text-button,
.card-remove {
  border: 0;
  background: transparent;
  color: var(--green-strong);
  font: inherit;
  font-size: 13px;
  font-weight: 700;
  cursor: pointer;
}
.text-button {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}
.text-button svg {
  width: 15px;
  height: 15px;
}
.card-remove {
  position: absolute;
  right: 10px;
  top: 8px;
  color: var(--danger);
}
.inline-row {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 8px;
  margin: 8px 0;
}
.inline-row--translation {
  grid-template-columns: 2fr 1fr auto auto;
}
.translate-button {
  min-height: 30px;
  align-self: stretch;
  padding: 0 10px;
  border: 1px solid var(--tone, var(--control-border));
  border-radius: 7px;
  background: var(--tone-soft, var(--surface-strong));
  color: var(--tone, var(--text-secondary));
  font-size: 10px;
  font-weight: 700;
  cursor: pointer;
  white-space: nowrap;
}
.translate-button:disabled {
  opacity: 0.55;
  cursor: wait;
}
.inline-row--summary {
  align-items: start;
}
/* 译文语言选择框与翻译按钮：与正文简介语言选择框同高（42px），不随译文 textarea 拉伸 */
.inline-row--summary .searchable-select {
  height: 42px;
  align-self: start;
}
.inline-row--summary :deep(.searchable-select__control) {
  height: 100%;
  min-height: 42px;
}
.inline-row--summary .translate-button {
  min-height: 42px;
  align-self: start;
}
.inline-row--translation input {
  min-height: 42px;
}
.import-panel {
  margin: 20px 0 0;
}
.import-body {
  margin-top: 10px;
  padding: 12px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
}
.import-hint {
  margin: 0 0 10px;
  color: var(--text-tertiary);
  font-size: 11px;
}
.import-options {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  margin: 0 0 10px;
}
.import-mode {
  display: inline-flex;
  gap: 2px;
  padding: 3px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface);
}
.import-mode button {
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
.import-mode button.active {
  background: var(--tone-soft, var(--surface-active));
  color: var(--tone, var(--accent));
}
.import-use-id {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  color: var(--text-secondary);
  font-size: 11px;
  cursor: pointer;
  user-select: none;
}
.import-use-id input {
  width: 15px;
  min-height: 15px;
  margin: 0;
  flex-shrink: 0;
  accent-color: var(--tone, var(--green));
  cursor: pointer;
}
.import-controls {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: center;
}
.import-controls :deep(.searchable-select__control) {
  min-height: 34px;
}
.import-controls input {
  min-height: 34px;
  min-width: 0;
  flex: 1;
  padding: 0 11px;
  border: 1px solid var(--control-border);
  border-radius: 8px;
  background: var(--surface-strong);
  color: var(--ink);
  font-size: 12px;
}
.import-search-btn {
  min-height: 34px;
  padding: 0 14px;
  border: 1px solid var(--control-border);
  border-radius: 8px;
  background: var(--surface-strong);
  color: var(--text-secondary);
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
  white-space: nowrap;
}
.import-search-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.import-results {
  display: grid;
  gap: 6px;
  margin-top: 10px;
  max-height: 240px;
  overflow-y: auto;
}
.import-result {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 7px 10px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface-strong);
  color: var(--text-secondary);
  text-align: left;
  cursor: pointer;
}
.import-result:hover {
  border-color: var(--tone, var(--control-border));
}
.import-result img {
  width: 32px;
  height: 44px;
  object-fit: cover;
  border-radius: 4px;
}
.import-result span {
  min-width: 0;
  flex: 1;
}
.import-result strong {
  display: block;
  overflow: hidden;
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.import-result small {
  color: var(--text-tertiary);
  font-size: 9px;
}
.import-result em {
  flex: 0 0 auto;
  color: var(--tone, var(--text-secondary));
  font-size: 10px;
  font-style: normal;
  font-weight: 700;
}
.danger-icon {
  width: 42px;
  min-height: 42px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 1px solid var(--danger);
  border-radius: 9px;
  background: var(--danger-soft);
  color: var(--danger);
  cursor: pointer;
}
.danger-icon svg {
  width: 18px;
  height: 18px;
}
.danger-icon:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}
.sub-card,
.group-card {
  position: relative;
  margin: 10px 0;
  padding: 20px 16px 15px;
  border: 1px solid var(--line);
  border-radius: 13px;
  background: var(--surface-hover);
}
.group-card {
  padding-top: 15px;
}
.group-card__header {
  align-items: end;
  margin-bottom: 12px;
}
.field--number {
  width: 150px;
}
.member-list {
  margin: 10px 0;
  padding: 0;
  list-style: none;
}
.member-list li {
  display: grid;
  grid-template-columns: 30px 1fr auto;
  align-items: center;
  gap: 10px;
  padding: 10px 4px;
  border-top: 1px solid var(--line);
}
.member-order {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  background: var(--green-soft);
  color: var(--green-strong);
  font-size: 11px;
  font-weight: 800;
}
.member-list strong {
  display: block;
  font-size: 13px;
}
.member-list code {
  color: var(--muted);
  font-size: 11px;
}
.member-actions {
  display: flex;
  gap: 4px;
}
.member-actions button {
  width: 28px;
  height: 28px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 1px solid var(--control-border);
  border-radius: 7px;
  background: var(--surface-strong);
  cursor: pointer;
}
.member-actions button svg {
  width: 15px;
  height: 15px;
}
.member-actions button:disabled {
  opacity: 0.35;
}
.member-picker {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 8px;
}
.empty-note {
  color: var(--muted);
  font-size: 13px;
}
.form-error {
  margin: 20px 0 0;
  padding: 12px 14px;
  border-left: 3px solid var(--danger);
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 13px;
}
.editor__footer {
  position: sticky;
  bottom: -24px;
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  margin: 26px -28px -24px;
  padding: 17px 28px;
  border-top: 1px solid var(--line);
  background: var(--surface);
}
.primary-button,
.secondary-button {
  min-height: 40px;
  padding: 0 17px;
  border-radius: 9px;
  font: inherit;
  font-size: 13px;
  font-weight: 750;
  cursor: pointer;
}
.primary-button {
  border: 1px solid var(--tone);
  background: var(--tone-soft);
  color: var(--tone);
}
.secondary-button {
  border: 1px solid var(--control-border);
  background: var(--surface-strong);
  color: var(--text-secondary);
}
.primary-button:disabled,
.secondary-button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
@media (max-width: 700px) {
  .modal-backdrop {
    padding: 0;
  }
  .editor {
    max-height: 100vh;
    height: 100%;
    border-radius: 0;
  }
  .editor__header,
  .editor__body {
    padding-left: 18px;
    padding-right: 18px;
  }
  .field-grid,
  .field-grid--three {
    grid-template-columns: 1fr;
  }
  .field--wide,
  .field--full {
    grid-column: auto;
  }
  .section-heading,
  .repeat-heading {
    flex-wrap: wrap;
  }
  .heading-field {
    width: 100%;
  }
  .heading-field :deep(.searchable-select) {
    flex: 1;
    width: auto;
  }
  .member-picker {
    grid-template-columns: 1fr;
  }
  .editor__footer {
    margin-left: -18px;
    margin-right: -18px;
    padding-left: 18px;
    padding-right: 18px;
  }
}
</style>
