<script setup lang="ts">
import { computed, onMounted, reactive, ref, toRaw, watch } from 'vue'
import { ArrowDown, ArrowUp, Download, Languages, Loader2, Plus, Search, X } from '@lucide/vue'
import { toast } from 'vue-sonner'
import { ct } from '@/calendarI18n'
import { formatDuration, parseDuration } from '@/duration'
import {
  EPISODE_TYPES,
  episodeTypeLabel,
  localizeLanguage,
  localizeTitle,
  resourceLabelKey,
  t,
} from '@/i18n'
import {
  enabledMetadataProviders,
  loadProviders,
  METADATA_CATEGORY_IDS,
  searchMetadata,
  translateText,
  type MetadataCandidate,
  type MetadataCategoryId,
  type RegisteredProvider,
} from '@/settings'
import type {
  Episode,
  EpisodeType,
  Images,
  ItemSummary,
  LibraryModel,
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
} from '@/types'
import { RESOURCES } from '@/types'
import { LANGUAGE_OPTIONS } from './languages'
import LanguageMultiSelect from './LanguageMultiSelect.vue'
import SearchableSelect from './SearchableSelect.vue'
import { Badge } from './ui/badge'
import { Button } from './ui/button'
import { Checkbox } from './ui/checkbox'
import { DatePicker } from './ui/date-picker'
import { Input } from './ui/input'
import { Label } from './ui/label'
import { ScrollArea } from './ui/scroll-area'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from './ui/select'
import { Separator } from './ui/separator'
import { Switch } from './ui/switch'
import { Textarea } from './ui/textarea'

interface CollectionGroupEditor {
  number: string
  ids: number[]
  picker: string
}

interface EditorState {
  id: number
  nsfw: boolean
  yearText: string
  date: string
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
  summaryText: string
  summaryLanguage: string
  summaryTranslations: Translation[]
  tags: string[]
  images: Images
  showIdPicker: string
  episodeType: EpisodeType
  sortText: string
  epText: string
  airdate: string
  durationText: string
}

const props = defineProps<{
  resource: ResourceName
  initial?: LibraryModel
  members: ItemSummary[]
  busy: boolean
  defaultShowId?: number
  defaultDate?: string
}>()

const emit = defineEmits<{
  submit: [payload: unknown]
  cancel: []
}>()

const formError = ref('')
const tagDraft = ref('')

const languageSelectOptions = computed(() =>
  LANGUAGE_OPTIONS.map((opt) => ({
    value: opt.value,
    label: `${localizeLanguage(opt.value)} (${opt.value})`,
  })),
)

const linkStatusOptions = computed(() => [
  { value: 'unknown', label: t('statusUnknown') },
  { value: 'active', label: t('active') },
  { value: 'dead', label: t('dead') },
])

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
    yearText: '',
    date: '',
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
    summaryText: '',
    summaryLanguage: 'und',
    summaryTranslations: [],
    tags: [],
    images: { large: '', common: '', medium: '', small: '', grid: '' },
    showIdPicker: '',
    episodeType: 'main',
    sortText: '0',
    epText: '0',
    airdate: '',
    durationText: '',
  }
}

const form = reactive<EditorState>(emptyState())

const definition = computed(() => RESOURCES[props.resource])
const isNovel = computed(() => props.resource === 'novel')
const isMedia = computed(() => props.resource === 'movie' || props.resource === 'show')
const isEpisode = computed(() => props.resource === 'episode')
const isCollection = computed(() => definition.value.collection)
const heading = computed(() =>
  props.initial
    ? `${t('edit')} · ${t(resourceLabelKey(props.resource))}`
    : t('addNew', { name: t(resourceLabelKey(props.resource)) }),
)

function resetFromProps() {
  Object.assign(form, emptyState())
  formError.value = ''
  tagDraft.value = ''

  if (!props.initial) {
    if (props.defaultShowId && isEpisode.value) {
      form.showIdPicker = String(props.defaultShowId)
    }
    if (props.defaultDate && (isNovel.value || isMedia.value)) {
      form.date = props.defaultDate
      const y = props.defaultDate.slice(0, 4)
      if (/^\d{4}$/.test(y)) form.yearText = y
    }
    return
  }

  const item = clone(props.initial)
  form.id = item.id
  form.nsfw = item.nsfw
  form.originalText = item.title.original.text
  form.originalLanguage = item.title.original.language
  form.translations = clone(item.title.translations)
  if (item.summary) {
    form.summaryText = item.summary.original.text
    form.summaryLanguage = item.summary.original.language
    form.summaryTranslations = clone(item.summary.translations)
  }

  if (isNovel.value) {
    const novel = item as Novel
    form.yearText = novel.year != null ? String(novel.year) : ''
    form.date = novel.date ?? ''
    form.authors = novel.authors.length ? [...novel.authors] : ['']
    form.platforms = novel.platforms.map((p) => ({ name: p.name, url: p.url ?? '' }))
    form.novelDownloads = novel.downloads.map((d) => ({
      type: d.type,
      url: d.url,
      label: d.label ?? '',
      format: d.format ?? '',
      status: d.status,
      note: d.note ?? '',
    }))
    return
  }

  if (isMedia.value) {
    const media = item as Media
    form.yearText = media.year != null ? String(media.year) : ''
    form.languages = [...media.languages]
    form.platform = media.platform ?? ''
    form.date = media.date ?? ''
    form.tags = [...media.tags]
    form.images = {
      large: media.images?.large ?? '',
      common: media.images?.common ?? '',
      medium: media.images?.medium ?? '',
      small: media.images?.small ?? '',
      grid: media.images?.grid ?? '',
    }
    form.metadataSources = media.metadata_sources.map((s) => ({
      provider: s.provider,
      id: s.id,
      url: s.url ?? '',
    }))
    form.mediaDownloads = media.downloads.map((d) => ({
      type: d.type,
      url: d.url,
      label: d.label ?? '',
      status: d.status,
      audio_languages: [...d.audio_languages],
      subtitle_languages: [...d.subtitle_languages],
      note: d.note ?? '',
    }))
    return
  }

  if (isEpisode.value) {
    const episode = item as Episode
    form.showIdPicker = String(episode.show_id)
    form.episodeType = episode.type
    form.sortText = String(episode.sort)
    form.epText = String(episode.ep)
    form.airdate = episode.airdate ?? ''
    form.durationText = episode.duration != null ? formatDuration(episode.duration) : ''
    form.mediaDownloads = episode.downloads.map((d) => ({
      type: d.type,
      url: d.url,
      label: d.label ?? '',
      status: d.status,
      audio_languages: [...d.audio_languages],
      subtitle_languages: [...d.subtitle_languages],
      note: d.note ?? '',
    }))
    return
  }

  const record =
    props.resource === 'novelCollection'
      ? (item as NovelCollection).volumes
      : props.resource === 'movieCollection'
        ? (item as MovieCollection).installments
        : (item as ShowCollection).seasons
  const entries = Object.entries(record)
  form.groups = entries.length
    ? entries.map(([number, ids]) => ({ number, ids: [...ids], picker: '' }))
    : [{ number: '1', ids: [], picker: '' }]
}

watch(
  () => [props.resource, props.initial, props.defaultShowId, props.defaultDate],
  () => resetFromProps(),
  { immediate: true },
)

// 日期变化时若年份为空自动填充年份
watch(
  () => form.date,
  (val) => {
    const m = /^(\d{4})-\d{2}-\d{2}$/.exec(val.trim())
    if (m && !form.yearText.trim()) {
      form.yearText = m[1]!
    }
  },
)

const memberOptions = computed(() =>
  props.members.map((m) => ({
    value: String(m.id),
    label: `#${m.id} · ${localizeTitle(m.title)}${m.year ? ` (${m.year})` : ''}`,
  })),
)

function memberLabel(id: number): string {
  const m = props.members.find((entry) => entry.id === id)
  return m ? `#${id} ${localizeTitle(m.title)}` : `#${id}`
}

function addMemberToGroup(group: CollectionGroupEditor) {
  const id = Number(group.picker)
  if (!Number.isInteger(id) || id <= 0) return
  if (!group.ids.includes(id)) group.ids.push(id)
  group.picker = ''
}

function moveMember(group: CollectionGroupEditor, index: number, delta: -1 | 1) {
  const target = index + delta
  if (target < 0 || target >= group.ids.length) return
  const [id] = group.ids.splice(index, 1)
  if (id != null) group.ids.splice(target, 0, id)
}

function addTag() {
  const val = tagDraft.value.trim()
  if (val && !form.tags.includes(val)) form.tags.push(val)
  tagDraft.value = ''
}

function optional(value: string | null | undefined): string | null {
  return value?.trim() || null
}

function nonEmpty(values: string[]): string[] {
  return values.map((v) => v.trim()).filter(Boolean)
}

function parseOptionalYear(raw: string): { ok: boolean; value: number | null } {
  const trimmed = raw.trim()
  if (!trimmed) return { ok: true, value: null }
  if (!/^\d{1,4}$/.test(trimmed)) return { ok: false, value: null }
  const n = Number(trimmed)
  if (n < 1 || n > 9999) return { ok: false, value: null }
  return { ok: true, value: n }
}

function titlePayload(text: string, language: string, translations: Translation[]) {
  return {
    original: { text: text.trim(), language: language.trim() },
    translations: translations
      .filter((tr) => tr.text.trim() || tr.language.trim())
      .map((tr) => ({ text: tr.text.trim(), language: tr.language.trim() })),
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
  return form.mediaDownloads.map((d) => ({
    type: d.type.trim(),
    url: d.url.trim(),
    status: d.status,
    audio_languages: nonEmpty(d.audio_languages),
    subtitle_languages: nonEmpty(d.subtitle_languages),
    label: optional(d.label),
    note: optional(d.note),
  }))
}

// 翻译辅助
const translatingKey = ref('')

async function translateFor(kind: 'title' | 'summary', index: number) {
  const source = kind === 'title' ? form.originalText : form.summaryText
  const sourceLanguage = kind === 'title' ? form.originalLanguage : form.summaryLanguage
  const translation = kind === 'title' ? form.translations[index] : form.summaryTranslations[index]
  if (!translation) return
  if (!source.trim()) {
    formError.value = t('formFillOriginal')
    return
  }
  if (!translation.language.trim()) {
    formError.value = t('formFillTargetLang')
    return
  }
  translatingKey.value = `${kind}-${index}`
  formError.value = ''
  try {
    translation.text = await translateText(
      source.trim(),
      translation.language,
      undefined,
      sourceLanguage,
    )
  } catch (err) {
    formError.value = err instanceof Error ? err.message : String(err)
  } finally {
    translatingKey.value = ''
  }
}

// 从外部数据源导入
const importOpen = ref(false)
const importKeyword = ref('')
const importSearching = ref(false)
const importSearched = ref(false)
const importResults = ref<MetadataCandidate[]>([])
const importUseId = ref(false)
const importById = ref(false)
const registeredProviders = ref<RegisteredProvider[]>([])
const providersLoading = ref(false)
const providersError = ref('')

const importProviders = computed(() => {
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
      ? enabledMetadataProviders(category).map((p) => p.id)
      : METADATA_CATEGORY_IDS.flatMap((id) => enabledMetadataProviders(id)).map((p) => p.id),
  )
  return registeredProviders.value.filter((p) => enabledIds.has(p.id))
})

const importProviderId = ref('')
watch(
  importProviders,
  (providers) => {
    if (!providers.some((p) => p.id === importProviderId.value)) {
      importProviderId.value = providers[0]?.id ?? ''
    }
  },
  { immediate: true },
)

async function loadProviderRegistry() {
  providersLoading.value = true
  providersError.value = ''
  try {
    registeredProviders.value = await loadProviders()
  } catch (err) {
    providersError.value = err instanceof Error ? err.message : String(err)
  } finally {
    providersLoading.value = false
  }
}

onMounted(() => {
  void loadProviderRegistry()
})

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
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err))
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
    form.date = item.date
    const y = item.date.slice(0, 4)
    if (/^\d{4}$/.test(y)) form.yearText = y
  }
  if (item.image && isMedia.value && !form.images.common) {
    form.images.common = item.image
  }
  if (importUseId.value && isMedia.value) {
    const provider = importProviderId.value
    const existing = form.metadataSources.find((s) => s.provider.trim() === provider)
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

function submit() {
  formError.value = ''
  const common = form.id ? { id: form.id } : {}

  if (isNovel.value) {
    if (!form.originalText.trim() || !form.originalLanguage.trim()) {
      formError.value = t('formFillTitle')
      return
    }
    const authors = nonEmpty(form.authors)
    if (authors.length === 0) {
      formError.value = '请至少填写一位作者。'
      return
    }
    const parsedYear = parseOptionalYear(form.yearText)
    if (!parsedYear.ok) {
      formError.value = '年份必须为 1 至 9999 的整数。'
      return
    }
    emit('submit', {
      ...common,
      title: titlePayload(form.originalText, form.originalLanguage, form.translations),
      nsfw: form.nsfw,
      year: parsedYear.value,
      date: optional(form.date),
      authors,
      platforms: form.platforms
        .filter((p) => p.name.trim())
        .map((p) => ({ name: p.name.trim(), url: optional(p.url) })),
      summary: summaryPayload(),
      downloads: form.novelDownloads.map((d) => ({
        type: d.type.trim(),
        url: d.url.trim(),
        status: d.status,
        label: optional(d.label),
        format: optional(d.format),
        note: optional(d.note),
      })),
    })
    return
  }

  if (isMedia.value) {
    if (!form.originalText.trim() || !form.originalLanguage.trim()) {
      formError.value = t('formFillTitle')
      return
    }
    const parsedYear = parseOptionalYear(form.yearText)
    if (!parsedYear.ok) {
      formError.value = '年份必须为 1 至 9999 的整数。'
      return
    }
    emit('submit', {
      ...common,
      title: titlePayload(form.originalText, form.originalLanguage, form.translations),
      nsfw: form.nsfw,
      year: parsedYear.value,
      languages: nonEmpty(form.languages),
      platform: optional(form.platform),
      date: optional(form.date),
      summary: summaryPayload(),
      images: optionalImages(),
      tags: nonEmpty(form.tags),
      metadata_sources: form.metadataSources
        .filter((s) => s.provider.trim() || s.id.trim())
        .map((s) => ({ provider: s.provider.trim(), id: s.id.trim(), url: optional(s.url) })),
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
    if (!Number.isInteger(showId) || showId <= 0) {
      formError.value = t('formSelectShowRequired')
      return
    }
    const duration = parseDuration(form.durationText)
    if (form.durationText.trim() && duration == null) {
      formError.value = t('formDurationFormat')
      return
    }
    const sortVal = Number(form.sortText || '0')
    const epVal = Number.parseInt(form.epText || '0', 10)
    if (!Number.isFinite(sortVal) || sortVal < 0) {
      formError.value = '排序必须为非负数字。'
      return
    }
    if (!Number.isFinite(epVal) || epVal < 0) {
      formError.value = '集数必须为非负整数。'
      return
    }
    emit('submit', {
      ...common,
      show_id: showId,
      title: titlePayload(form.originalText, form.originalLanguage, form.translations),
      nsfw: form.nsfw,
      type: form.episodeType,
      sort: sortVal,
      ep: epVal,
      airdate: optional(form.airdate),
      duration,
      summary: summaryPayload(),
      downloads: mediaDownloadsPayload(),
    })
    return
  }

  // Collection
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
    ...common,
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
  <form class="flex h-full max-h-[82vh] flex-col" @submit.prevent="submit">
    <div class="flex items-center justify-between border-b border-border pb-3 pr-8">
      <div>
        <p class="text-[11px] font-medium uppercase tracking-wider text-primary">
          {{ t(resourceLabelKey(resource)) }}
        </p>
        <h2 class="text-lg font-semibold">{{ heading }}</h2>
      </div>
      <Badge v-if="form.id" variant="secondary" class="font-mono">ID #{{ form.id }}</Badge>
    </div>

    <ScrollArea class="flex-1 min-h-0 pr-3 -mr-3 my-3">
      <div class="space-y-5 pb-2">
        <!-- 错误提示 -->
        <div
          v-if="formError"
          class="rounded-lg border border-destructive/40 bg-destructive/15 px-3 py-2 text-xs text-destructive"
        >
          {{ formError }}
        </div>

        <!-- 从元数据数据源导入（仅小说 / 电影 / 剧集） -->
        <div v-if="isNovel || isMedia" class="rounded-lg border border-border bg-background/60 p-3">
          <button
            type="button"
            class="flex w-full items-center justify-between text-xs font-medium text-primary cursor-pointer"
            @click="importOpen = !importOpen"
          >
            <span class="inline-flex items-center gap-1.5">
              <Download class="size-3.5" />
              {{ t('importFromSource') }}
            </span>
            <span class="text-muted-foreground">{{ importOpen ? '−' : '+' }}</span>
          </button>

          <div v-if="importOpen" class="mt-3 space-y-3 border-t border-border pt-3">
            <p class="text-xs text-muted-foreground">{{ t('importHint') }}</p>
            <p v-if="providersLoading" class="text-xs text-muted-foreground">{{ t('loading') }}</p>
            <p v-else-if="providersError" class="text-xs text-destructive">
              {{ t('settingsProvidersFailed', { message: providersError }) }}
            </p>
            <p v-else-if="importProviders.length === 0" class="text-xs text-muted-foreground">
              {{ t('importNoProvider') }}
            </p>
            <template v-else>
              <div class="flex flex-wrap items-center gap-2">
                <Select v-model="importProviderId">
                  <SelectTrigger class="h-8 w-40 text-xs">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem v-for="p in importProviders" :key="p.id" :value="p.id">
                      {{ p.name }}
                    </SelectItem>
                  </SelectContent>
                </Select>

                <div class="inline-flex rounded-md bg-secondary p-0.5 text-xs">
                  <button
                    type="button"
                    class="rounded px-2 py-1 cursor-pointer"
                    :class="
                      !importById
                        ? 'bg-background text-foreground shadow-xs'
                        : 'text-muted-foreground'
                    "
                    @click="importById = false"
                  >
                    {{ t('importKeywordMode') }}
                  </button>
                  <button
                    type="button"
                    class="rounded px-2 py-1 cursor-pointer"
                    :class="
                      importById
                        ? 'bg-background text-foreground shadow-xs'
                        : 'text-muted-foreground'
                    "
                    @click="importById = true"
                  >
                    {{ t('importIdMode') }}
                  </button>
                </div>

                <label
                  v-if="isMedia"
                  class="inline-flex items-center gap-1.5 text-xs text-muted-foreground cursor-pointer"
                >
                  <Checkbox v-model="importUseId" />
                  <span>{{ t('importUseSourceId') }}</span>
                </label>
              </div>

              <div class="flex gap-2">
                <Input
                  v-model="importKeyword"
                  :placeholder="
                    importById ? t('importIdPlaceholder') : t('importSearchPlaceholder')
                  "
                  class="h-8 text-xs"
                  @keydown.enter.prevent="searchImport"
                />
                <Button size="sm" :disabled="importSearching" @click="searchImport">
                  <Loader2 v-if="importSearching" class="size-3.5 animate-spin" />
                  <Search v-else class="size-3.5" />
                  <span>{{ t('importSearch') }}</span>
                </Button>
              </div>

              <div v-if="importResults.length > 0" class="max-h-52 space-y-1.5 overflow-y-auto">
                <div
                  v-for="cand in importResults"
                  :key="cand.source_id"
                  class="flex items-center justify-between gap-2 rounded-lg border border-border bg-card p-2 text-xs"
                >
                  <div class="flex items-center gap-2 min-w-0">
                    <img
                      v-if="cand.image"
                      :src="cand.image"
                      alt=""
                      class="size-10 shrink-0 rounded object-cover"
                    />
                    <div class="min-w-0">
                      <div class="truncate font-medium">{{ cand.title_cn || cand.title }}</div>
                      <div class="truncate text-[11px] text-muted-foreground">
                        {{ cand.title }} {{ cand.date ? `· ${cand.date}` : '' }}
                      </div>
                    </div>
                  </div>
                  <Button size="xs" variant="secondary" @click="applyImport(cand)">
                    {{ t('importApply') }}
                  </Button>
                </div>
              </div>
              <p
                v-else-if="importSearched && !importSearching"
                class="text-xs text-muted-foreground"
              >
                {{ t('importEmpty') }}
              </p>
            </template>
          </div>
        </div>

        <!-- 标题与译名 -->
        <section class="space-y-3">
          <div class="flex items-center justify-between">
            <h3 class="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
              {{ t('titleInfo') }}
            </h3>
            <label class="inline-flex items-center gap-2 text-xs font-medium cursor-pointer">
              <span class="text-muted-foreground">NSFW</span>
              <Switch v-model="form.nsfw" />
            </label>
          </div>

          <div class="grid gap-3 sm:grid-cols-[1fr_11rem]">
            <div class="space-y-1.5">
              <Label>{{ t('name') }} *</Label>
              <Input v-model="form.originalText" :placeholder="t('name')" />
            </div>
            <div class="space-y-1.5">
              <Label>{{ t('originalLanguage') }} *</Label>
              <SearchableSelect
                v-model="form.originalLanguage"
                :options="languageSelectOptions"
                :label="t('originalLanguage')"
                searchable
                allow-custom
              />
            </div>
          </div>

          <!-- 标题译名列表 -->
          <div class="space-y-2">
            <div class="flex items-center justify-between">
              <Label class="text-xs text-muted-foreground"
                >{{ t('translationCount') }} ({{ form.translations.length }})</Label
              >
              <Button
                variant="outline"
                size="xs"
                @click="form.translations.push({ text: '', language: 'zh-Hans' })"
              >
                <Plus class="size-3" />
                <span>添加译名</span>
              </Button>
            </div>
            <div
              v-for="(tr, idx) in form.translations"
              :key="idx"
              class="grid items-center gap-2 sm:grid-cols-[1fr_10rem_auto]"
            >
              <Input v-model="tr.text" placeholder="译名文本" class="h-8 text-xs" />
              <SearchableSelect
                v-model="tr.language"
                :options="languageSelectOptions"
                label="译名语言"
                searchable
                allow-custom
              />
              <div class="flex items-center gap-1">
                <Button
                  variant="outline"
                  size="icon-xs"
                  :disabled="translatingKey === `title-${idx}`"
                  aria-label="翻译"
                  @click="translateFor('title', idx)"
                >
                  <Loader2 v-if="translatingKey === `title-${idx}`" class="size-3.5 animate-spin" />
                  <Languages v-else class="size-3.5" />
                </Button>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label="移除"
                  @click="form.translations.splice(idx, 1)"
                >
                  <X class="size-3.5" />
                </Button>
              </div>
            </div>
          </div>
        </section>

        <Separator />

        <!-- 基本资料：小说 -->
        <section v-if="isNovel" class="space-y-3">
          <h3 class="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
            {{ t('basicInfo') }}
          </h3>
          <div class="grid gap-3 sm:grid-cols-2">
            <div class="space-y-1.5">
              <Label>{{ ct('dateLabel') }}</Label>
              <DatePicker v-model="form.date" :placeholder="ct('datePlaceholder')" />
            </div>
            <div class="space-y-1.5">
              <Label>{{ t('year') }}</Label>
              <Input v-model="form.yearText" inputmode="numeric" placeholder="例如 2026" />
            </div>
          </div>

          <!-- 作者 -->
          <div class="space-y-2">
            <div class="flex items-center justify-between">
              <Label>{{ t('authors') }} *</Label>
              <Button variant="outline" size="xs" @click="form.authors.push('')">
                <Plus class="size-3" /> 添加作者
              </Button>
            </div>
            <div v-for="(_, idx) in form.authors" :key="idx" class="flex items-center gap-2">
              <Input v-model="form.authors[idx]" placeholder="作者名称" class="h-8 text-xs" />
              <Button
                v-if="form.authors.length > 1"
                variant="ghost"
                size="icon-xs"
                @click="form.authors.splice(idx, 1)"
              >
                <X class="size-3.5" />
              </Button>
            </div>
          </div>

          <!-- 发布平台 -->
          <div class="space-y-2">
            <div class="flex items-center justify-between">
              <Label>{{ t('platforms') }}</Label>
              <Button
                variant="outline"
                size="xs"
                @click="form.platforms.push({ name: '', url: '' })"
              >
                <Plus class="size-3" /> 添加平台
              </Button>
            </div>
            <div
              v-for="(plat, idx) in form.platforms"
              :key="idx"
              class="grid items-center gap-2 sm:grid-cols-[10rem_1fr_auto]"
            >
              <Input v-model="plat.name" placeholder="平台名称" class="h-8 text-xs" />
              <Input v-model="plat.url" placeholder="平台链接（可选）" class="h-8 text-xs" />
              <Button variant="ghost" size="icon-xs" @click="form.platforms.splice(idx, 1)">
                <X class="size-3.5" />
              </Button>
            </div>
          </div>
        </section>

        <!-- 基本资料：电影 / 剧集 -->
        <section v-if="isMedia" class="space-y-3">
          <h3 class="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
            {{ t('basicInfo') }}
          </h3>
          <div class="grid gap-3 sm:grid-cols-3">
            <div class="space-y-1.5">
              <Label>{{ ct('dateLabel') }}</Label>
              <DatePicker v-model="form.date" :placeholder="ct('datePlaceholder')" />
            </div>
            <div class="space-y-1.5">
              <Label>{{ t('year') }}</Label>
              <Input v-model="form.yearText" inputmode="numeric" placeholder="例如 2026" />
            </div>
            <div class="space-y-1.5">
              <Label>{{ t('platform') }}</Label>
              <Input v-model="form.platform" placeholder="TV / 剧场版 / WEB…" />
            </div>
          </div>

          <div class="space-y-1.5">
            <Label>{{ t('workLanguages') }}</Label>
            <LanguageMultiSelect v-model="form.languages" :label="t('workLanguages')" />
          </div>

          <!-- 标签 -->
          <div class="space-y-2">
            <Label>{{ t('tags') }}</Label>
            <div class="flex gap-2">
              <Input
                v-model="tagDraft"
                placeholder="输入标签后回车添加"
                class="h-8 text-xs"
                @keydown.enter.prevent="addTag"
              />
              <Button variant="outline" size="sm" @click="addTag">
                <Plus class="size-3.5" />
              </Button>
            </div>
            <div v-if="form.tags.length" class="flex flex-wrap gap-1.5">
              <Badge
                v-for="(tag, idx) in form.tags"
                :key="tag + idx"
                variant="secondary"
                class="gap-1 pr-1"
              >
                <span>{{ tag }}</span>
                <button
                  type="button"
                  class="rounded hover:bg-background/60 p-0.5 cursor-pointer"
                  @click="form.tags.splice(idx, 1)"
                >
                  <X class="size-2.5" />
                </button>
              </Badge>
            </div>
          </div>

          <!-- 封面链接 -->
          <div class="space-y-2">
            <Label>{{ t('cover') }} (URL)</Label>
            <div class="grid gap-2 sm:grid-cols-2">
              <Input
                v-model="form.images.common"
                placeholder="common 封面 URL"
                class="h-8 text-xs"
              />
              <Input v-model="form.images.large" placeholder="large 封面 URL" class="h-8 text-xs" />
              <Input
                v-model="form.images.medium"
                placeholder="medium 封面 URL"
                class="h-8 text-xs"
              />
              <Input v-model="form.images.small" placeholder="small 封面 URL" class="h-8 text-xs" />
            </div>
          </div>

          <!-- 元数据来源 -->
          <div class="space-y-2">
            <div class="flex items-center justify-between">
              <Label>{{ t('metadataSources') }}</Label>
              <Button
                variant="outline"
                size="xs"
                @click="form.metadataSources.push({ provider: '', id: '', url: '' })"
              >
                <Plus class="size-3" /> 添加来源
              </Button>
            </div>
            <div
              v-for="(src, idx) in form.metadataSources"
              :key="idx"
              class="grid items-center gap-2 sm:grid-cols-[8rem_8rem_1fr_auto]"
            >
              <Input v-model="src.provider" placeholder="provider" class="h-8 text-xs" />
              <Input v-model="src.id" placeholder="source id" class="h-8 text-xs" />
              <Input v-model="src.url" placeholder="URL（可选）" class="h-8 text-xs" />
              <Button variant="ghost" size="icon-xs" @click="form.metadataSources.splice(idx, 1)">
                <X class="size-3.5" />
              </Button>
            </div>
          </div>
        </section>

        <!-- 基本资料：单集 -->
        <section v-if="isEpisode" class="space-y-3">
          <h3 class="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
            {{ t('episodeInfo') }}
          </h3>
          <div class="grid gap-3 sm:grid-cols-2">
            <div class="space-y-1.5">
              <Label>{{ t('belongsShow') }} (Show ID) *</Label>
              <SearchableSelect
                v-if="memberOptions.length > 0"
                v-model="form.showIdPicker"
                :options="memberOptions"
                :label="t('belongsShow')"
                searchable
                allow-custom
              />
              <Input v-else v-model="form.showIdPicker" inputmode="numeric" placeholder="Show ID" />
            </div>
            <div class="space-y-1.5">
              <Label>{{ t('type') }}</Label>
              <Select v-model="form.episodeType">
                <SelectTrigger class="h-9 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem v-for="code in EPISODE_TYPES" :key="code" :value="code">
                    {{ episodeTypeLabel(code) }}
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
            <div class="space-y-1.5">
              <Label>{{ t('episodeNumber') }}</Label>
              <Input v-model="form.epText" inputmode="numeric" placeholder="1" />
            </div>
            <div class="space-y-1.5">
              <Label>{{ t('sort') }}</Label>
              <Input v-model="form.sortText" inputmode="decimal" placeholder="1" />
            </div>
            <div class="space-y-1.5">
              <Label>{{ t('airDate') }}</Label>
              <DatePicker v-model="form.airdate" :placeholder="ct('datePlaceholder')" />
            </div>
            <div class="space-y-1.5">
              <Label>{{ t('duration') }}</Label>
              <Input v-model="form.durationText" placeholder="例如 24:00 或 1440" />
            </div>
          </div>
        </section>

        <!-- 集合成员分组 -->
        <section v-if="isCollection" class="space-y-3">
          <div class="flex items-center justify-between">
            <h3 class="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
              {{ t('collectionMembers') }}
            </h3>
            <Button
              variant="outline"
              size="xs"
              @click="
                form.groups.push({ number: String(form.groups.length + 1), ids: [], picker: '' })
              "
            >
              <Plus class="size-3" /> 添加{{ definition.groupLabel }}
            </Button>
          </div>
          <div
            v-for="(group, gIdx) in form.groups"
            :key="gIdx"
            class="space-y-2.5 rounded-lg border border-border bg-background/60 p-3"
          >
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-2">
                <Label class="text-xs whitespace-nowrap">{{ definition.groupLabel }}</Label>
                <Input
                  v-model="group.number"
                  inputmode="numeric"
                  class="h-8 w-20 text-xs font-mono"
                />
              </div>
              <Button
                v-if="form.groups.length > 1"
                variant="ghost"
                size="icon-xs"
                @click="form.groups.splice(gIdx, 1)"
              >
                <X class="size-3.5" />
              </Button>
            </div>
            <div class="flex gap-2">
              <div class="flex-1">
                <SearchableSelect
                  v-model="group.picker"
                  :options="memberOptions"
                  label="选择成员"
                  placeholder="搜索或输入成员 ID…"
                  searchable
                  allow-custom
                />
              </div>
              <Button variant="secondary" size="sm" @click="addMemberToGroup(group)">
                <Plus class="size-3.5" /> 添加
              </Button>
            </div>
            <div v-if="group.ids.length" class="space-y-1">
              <div
                v-for="(id, mIdx) in group.ids"
                :key="id"
                class="flex items-center justify-between rounded-md border border-border bg-card px-2.5 py-1.5 text-xs"
              >
                <span class="truncate">{{ memberLabel(id) }}</span>
                <div class="flex items-center gap-0.5">
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    :disabled="mIdx === 0"
                    @click="moveMember(group, mIdx, -1)"
                  >
                    <ArrowUp class="size-3" />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    :disabled="mIdx === group.ids.length - 1"
                    @click="moveMember(group, mIdx, 1)"
                  >
                    <ArrowDown class="size-3" />
                  </Button>
                  <Button variant="ghost" size="icon-xs" @click="group.ids.splice(mIdx, 1)">
                    <X class="size-3" />
                  </Button>
                </div>
              </div>
            </div>
          </div>
        </section>

        <Separator />

        <!-- 简介 -->
        <section class="space-y-3">
          <h3 class="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
            {{ t('summary') }}
          </h3>
          <div class="grid gap-3 sm:grid-cols-[1fr_11rem]">
            <Textarea v-model="form.summaryText" :rows="3" placeholder="原文简介（可选）" />
            <div class="space-y-1.5">
              <Label class="text-xs">{{ t('originalLanguage') }}</Label>
              <SearchableSelect
                v-model="form.summaryLanguage"
                :options="languageSelectOptions"
                label="简介语言"
                searchable
                allow-custom
              />
            </div>
          </div>

          <div class="space-y-2">
            <div class="flex items-center justify-between">
              <Label class="text-xs text-muted-foreground"
                >简介译文 ({{ form.summaryTranslations.length }})</Label
              >
              <Button
                variant="outline"
                size="xs"
                @click="form.summaryTranslations.push({ text: '', language: 'zh-Hans' })"
              >
                <Plus class="size-3" /> 添加简介译文
              </Button>
            </div>
            <div
              v-for="(tr, idx) in form.summaryTranslations"
              :key="idx"
              class="space-y-2 rounded-lg border border-border bg-background/60 p-2.5"
            >
              <div class="flex items-center justify-between gap-2">
                <div class="w-44">
                  <SearchableSelect
                    v-model="tr.language"
                    :options="languageSelectOptions"
                    label="简介译文语言"
                    searchable
                    allow-custom
                  />
                </div>
                <div class="flex items-center gap-1">
                  <Button
                    variant="outline"
                    size="xs"
                    :disabled="translatingKey === `summary-${idx}`"
                    @click="translateFor('summary', idx)"
                  >
                    <Loader2
                      v-if="translatingKey === `summary-${idx}`"
                      class="size-3 animate-spin"
                    />
                    <Languages v-else class="size-3" />
                    <span>翻译</span>
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    @click="form.summaryTranslations.splice(idx, 1)"
                  >
                    <X class="size-3.5" />
                  </Button>
                </div>
              </div>
              <Textarea v-model="tr.text" :rows="2" placeholder="译文简介" />
            </div>
          </div>
        </section>

        <!-- 下载链接（小说） -->
        <template v-if="isNovel">
          <Separator />
          <section class="space-y-3">
            <div class="flex items-center justify-between">
              <h3 class="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                {{ t('downloads') }} ({{ form.novelDownloads.length }})
              </h3>
              <Button
                variant="outline"
                size="xs"
                @click="form.novelDownloads.push(emptyNovelDownload())"
              >
                <Plus class="size-3" /> 添加下载链接
              </Button>
            </div>
            <div
              v-for="(dl, idx) in form.novelDownloads"
              :key="idx"
              class="space-y-2 rounded-lg border border-border bg-background/60 p-3"
            >
              <div class="grid gap-2 sm:grid-cols-[7rem_1fr_7rem_auto]">
                <Input v-model="dl.type" placeholder="类型 (tg/direct)" class="h-8 text-xs" />
                <Input v-model="dl.url" placeholder="下载 URL *" class="h-8 text-xs font-mono" />
                <Select v-model="dl.status">
                  <SelectTrigger class="h-8 text-xs"><SelectValue /></SelectTrigger>
                  <SelectContent>
                    <SelectItem v-for="st in linkStatusOptions" :key="st.value" :value="st.value">
                      {{ st.label }}
                    </SelectItem>
                  </SelectContent>
                </Select>
                <Button variant="ghost" size="icon-xs" @click="form.novelDownloads.splice(idx, 1)">
                  <X class="size-3.5" />
                </Button>
              </div>
              <div class="grid gap-2 sm:grid-cols-3">
                <Input v-model="dl.label" placeholder="标签（可选）" class="h-8 text-xs" />
                <Input v-model="dl.format" placeholder="格式（epub/txt…）" class="h-8 text-xs" />
                <Input v-model="dl.note" placeholder="备注（可选）" class="h-8 text-xs" />
              </div>
            </div>
          </section>
        </template>

        <!-- 下载链接（电影 / 剧集 / 单集） -->
        <template v-if="isMedia || isEpisode">
          <Separator />
          <section class="space-y-3">
            <div class="flex items-center justify-between">
              <h3 class="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                {{ t('mediaDownloads') }} ({{ form.mediaDownloads.length }})
              </h3>
              <Button
                variant="outline"
                size="xs"
                @click="form.mediaDownloads.push(emptyMediaDownload())"
              >
                <Plus class="size-3" /> 添加下载链接
              </Button>
            </div>
            <div
              v-for="(dl, idx) in form.mediaDownloads"
              :key="idx"
              class="space-y-2.5 rounded-lg border border-border bg-background/60 p-3"
            >
              <div class="grid gap-2 sm:grid-cols-[7rem_1fr_7rem_auto]">
                <Input v-model="dl.type" placeholder="类型 (tg/magnet)" class="h-8 text-xs" />
                <Input v-model="dl.url" placeholder="下载 URL *" class="h-8 text-xs font-mono" />
                <Select v-model="dl.status">
                  <SelectTrigger class="h-8 text-xs"><SelectValue /></SelectTrigger>
                  <SelectContent>
                    <SelectItem v-for="st in linkStatusOptions" :key="st.value" :value="st.value">
                      {{ st.label }}
                    </SelectItem>
                  </SelectContent>
                </Select>
                <Button variant="ghost" size="icon-xs" @click="form.mediaDownloads.splice(idx, 1)">
                  <X class="size-3.5" />
                </Button>
              </div>
              <div class="grid gap-2 sm:grid-cols-2">
                <Input
                  v-model="dl.label"
                  placeholder="标签（如 S01E01 / BDrip）"
                  class="h-8 text-xs"
                />
                <Input
                  v-model="dl.note"
                  placeholder="备注（如 1080p av1 opus）"
                  class="h-8 text-xs"
                />
              </div>
              <div class="grid gap-2 sm:grid-cols-2">
                <div class="space-y-1">
                  <Label class="text-[11px] text-muted-foreground">音频语言</Label>
                  <LanguageMultiSelect v-model="dl.audio_languages" label="音频语言" />
                </div>
                <div class="space-y-1">
                  <Label class="text-[11px] text-muted-foreground">字幕语言</Label>
                  <LanguageMultiSelect v-model="dl.subtitle_languages" label="字幕语言" />
                </div>
              </div>
            </div>
          </section>
        </template>
      </div>
    </ScrollArea>

    <div class="flex items-center justify-end gap-2 border-t border-border pt-3">
      <Button variant="outline" :disabled="busy" @click="emit('cancel')">{{
        ct('confirmCancel')
      }}</Button>
      <Button type="submit" :disabled="busy">
        <Loader2 v-if="busy" class="size-4 animate-spin" />
        <span>{{ t('save') }}</span>
      </Button>
    </div>
  </form>
</template>
