<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  BookOpen,
  Copy,
  ExternalLink,
  Film,
  Inbox,
  Layers,
  Loader2,
  Pencil,
  Plus,
  RefreshCw,
  Search,
  ShieldAlert,
  Trash2,
  Tv,
} from '@lucide/vue'
import { toast } from 'vue-sonner'
import { cn } from '@/lib/utils'
import { getStats, RESOURCE_APIS } from '@/api'
import { ct } from '@/calendarI18n'
import { formatDuration } from '@/duration'
import { episodeTypeLabel, localizeLanguage, localizeTitle, resourceLabelKey, t } from '@/i18n'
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
} from '@/types'
import { RESOURCE_GROUPS, RESOURCES } from '@/types'
import PaginationControl from './PaginationControl.vue'
import { Badge } from './ui/badge'
import { Button } from './ui/button'
import { Card, CardContent, CardHeader, CardTitle } from './ui/card'
import { Input } from './ui/input'
import { ScrollArea } from './ui/scroll-area'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from './ui/select'
import { Separator } from './ui/separator'

const props = defineProps<{
  mutating: boolean
  refreshVersion: number
}>()

const emit = defineEmits<{
  openCreate: [resource: ResourceName, defaultShowId?: number]
  openEdit: [resource: ResourceName, item: LibraryModel]
  requestDelete: [resource: ResourceName, id: number, title: string]
}>()

const route = useRoute()
const router = useRouter()

const ITEM_PAGE_SIZE = 20

function isResourceName(value: string): value is ResourceName {
  return value in RESOURCES
}

const resource = ref<ResourceName>('show')
const items = ref<ItemSummary[]>([])
const itemPage = ref(1)
const itemTotal = ref(0)
const selected = ref<LibraryModel | null>(null)
const stats = ref<Stats | null>(null)
const query = ref('')
const year = ref('__all__')
const loadingList = ref(false)
const loadingDetail = ref(false)
const showEpisodes = ref<ItemSummary[]>([])
const showEpisodesTotal = ref(0)
const showEpisodesLoading = ref(false)

let listGeneration = 0

const definition = computed(() => RESOURCES[resource.value])
const totalPages = computed(() => Math.max(1, Math.ceil(itemTotal.value / ITEM_PAGE_SIZE)))
const supportsYearFilter = computed(
  () => resource.value === 'novel' || resource.value === 'movie' || resource.value === 'show',
)

const yearOptions = computed(() => {
  const keys = Object.keys(stats.value?.by_year ?? {})
  const numeric = keys.filter((k) => /^\d+$/.test(k)).sort((a, b) => Number(b) - Number(a))
  const list = [{ value: '__all__', label: t('allYears') }]
  for (const y of numeric) {
    list.push({ value: y, label: `${y} (${stats.value?.by_year[y] ?? 0})` })
  }
  if (keys.includes('unknown')) {
    list.push({
      value: 'unknown',
      label: `${t('yearUnknown')} (${stats.value?.by_year.unknown ?? 0})`,
    })
  }
  return list
})

async function refreshStats() {
  try {
    stats.value = await getStats()
  } catch {
    // 忽略统计读取失败
  }
}

async function refreshItems() {
  const gen = ++listGeneration
  loadingList.value = true
  try {
    const result = await RESOURCE_APIS[resource.value].list({
      q: query.value.trim() || undefined,
      year: supportsYearFilter.value && year.value !== '__all__' ? year.value : undefined,
      page: itemPage.value,
      pageSize: ITEM_PAGE_SIZE,
    })
    if (gen !== listGeneration) return
    items.value = result.items
    itemPage.value = result.page
    itemTotal.value = result.total
  } catch (err) {
    if (gen !== listGeneration) return
    toast.error(err instanceof Error ? err.message : String(err))
  } finally {
    if (gen === listGeneration) loadingList.value = false
  }
}

async function loadShowEpisodes(showId: number) {
  showEpisodesLoading.value = true
  try {
    const result = await RESOURCE_APIS.episode.list({ showId, pageSize: 100 })
    if (resource.value !== 'show' || selected.value?.id !== showId) return
    showEpisodes.value = result.items
    showEpisodesTotal.value = result.total
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err))
  } finally {
    showEpisodesLoading.value = false
  }
}

async function loadDetail(id: number) {
  loadingDetail.value = true
  try {
    const item = await RESOURCE_APIS[resource.value].get(id)
    selected.value = item
    if (resource.value === 'show') {
      void loadShowEpisodes(item.id)
    } else {
      showEpisodes.value = []
      showEpisodesTotal.value = 0
    }
  } catch (err) {
    selected.value = null
    toast.error(err instanceof Error ? err.message : String(err))
  } finally {
    loadingDetail.value = false
  }
}

watch(
  () => [String(route.params.resource ?? ''), route.params.id] as const,
  async ([name, rawId]) => {
    if (!isResourceName(name)) return
    const id = rawId != null ? Number(rawId) : null
    const switched = name !== resource.value || items.value.length === 0
    if (switched) {
      resource.value = name
      itemPage.value = 1
      query.value = ''
      year.value = '__all__'
      selected.value = null
      showEpisodes.value = []
      await Promise.all([
        refreshStats(),
        refreshItems(),
        id != null ? loadDetail(id) : Promise.resolve(),
      ])
    } else if (id != null) {
      await loadDetail(id)
    } else {
      selected.value = null
    }
  },
  { immediate: true },
)

watch(
  () => props.refreshVersion,
  async () => {
    await Promise.all([
      refreshStats(),
      refreshItems(),
      selected.value ? loadDetail(selected.value.id) : Promise.resolve(),
    ])
  },
)

function switchResource(name: ResourceName) {
  void router.push(`/${name}`)
}

function selectItem(summary: ItemSummary) {
  void router.push(`/${resource.value}/${summary.id}`)
}

function onSearchSubmit() {
  itemPage.value = 1
  void refreshItems()
}

function onYearChange(next: string) {
  year.value = next
  itemPage.value = 1
  void refreshItems()
}

function onPageChange(next: number) {
  itemPage.value = next
  void refreshItems()
}

const selectedNovel = computed(() =>
  resource.value === 'novel' ? (selected.value as Novel | null) : null,
)
const selectedMedia = computed(() =>
  resource.value === 'movie' || resource.value === 'show' ? (selected.value as Media | null) : null,
)
const selectedEpisode = computed(() =>
  resource.value === 'episode' ? (selected.value as Episode | null) : null,
)
const selectedCollectionGroups = computed<[string, number[]][]>(() => {
  if (!selected.value || !definition.value.collection) return []
  const record =
    resource.value === 'novelCollection'
      ? (selected.value as NovelCollection).volumes
      : resource.value === 'movieCollection'
        ? (selected.value as MovieCollection).installments
        : (selected.value as ShowCollection).seasons
  return Object.entries(record)
})

function groupIcon(primary: ResourceName) {
  if (primary === 'novel') return BookOpen
  if (primary === 'movie') return Film
  return Tv
}

async function copyUrl(url: string) {
  try {
    await navigator.clipboard.writeText(url)
    toast.success(ct('linkCopied'))
  } catch {
    toast.error(url)
  }
}

function linkVariant(status: string): 'success' | 'destructive' | 'secondary' {
  if (status === 'active') return 'success'
  if (status === 'dead') return 'destructive'
  return 'secondary'
}
</script>

<template>
  <div class="flex min-h-0 flex-1 overflow-hidden">
    <!-- 左侧资源分类导航栏 -->
    <aside
      class="hidden md:flex w-52 shrink-0 flex-col border-r border-border bg-card/70 p-3 space-y-4"
    >
      <div class="space-y-3">
        <div v-for="group in RESOURCE_GROUPS" :key="group.primary" class="space-y-1">
          <div
            class="flex items-center gap-1.5 px-2 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground"
          >
            <component :is="groupIcon(group.primary)" class="size-3.5" />
            <span>{{ t(resourceLabelKey(group.primary)) }}</span>
          </div>
          <button
            v-for="name in [
              group.primary,
              group.collection,
              ...(group.episodes ? [group.episodes] : []),
            ]"
            :key="name"
            type="button"
            :class="
              cn(
                'flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-xs font-medium transition-colors cursor-pointer',
                resource === name
                  ? 'bg-primary/15 text-foreground'
                  : 'text-muted-foreground hover:bg-accent hover:text-foreground',
              )
            "
            @click="switchResource(name)"
          >
            <span>{{ t(resourceLabelKey(name)) }}</span>
            <span class="font-mono text-[11px] tabular-nums opacity-75">
              {{ stats?.by_type[RESOURCES[name].statsKey] ?? 0 }}
            </span>
          </button>
        </div>
      </div>
    </aside>

    <!-- 中间列表栏 -->
    <section
      class="flex w-full md:w-80 lg:w-96 shrink-0 flex-col border-r border-border bg-background"
    >
      <!-- 移动端分类选择 -->
      <div class="border-b border-border p-3 md:hidden">
        <Select
          :model-value="resource"
          @update:model-value="(v) => switchResource(v as ResourceName)"
        >
          <SelectTrigger class="h-8 text-xs"><SelectValue /></SelectTrigger>
          <SelectContent>
            <SelectItem v-for="key in Object.keys(RESOURCES)" :key="key" :value="key">
              {{ t(resourceLabelKey(key)) }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>

      <div class="space-y-2.5 border-b border-border p-3">
        <div class="flex items-center justify-between gap-2">
          <div class="min-w-0">
            <h2 class="text-sm font-semibold truncate">{{ t(resourceLabelKey(resource)) }}</h2>
            <p class="text-[11px] text-muted-foreground tabular-nums">
              {{ t('results', { count: itemTotal }) }}
            </p>
          </div>
          <div class="flex items-center gap-1">
            <Button variant="ghost" size="icon-xs" :disabled="loadingList" @click="refreshItems">
              <RefreshCw class="size-3.5" :class="loadingList && 'animate-spin'" />
            </Button>
            <Button size="xs" @click="emit('openCreate', resource)">
              <Plus class="size-3.5" />
              <span>{{ t('addNew', { name: '' }) }}</span>
            </Button>
          </div>
        </div>

        <form class="flex gap-1.5" @submit.prevent="onSearchSubmit">
          <div class="relative flex-1">
            <Search
              class="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground"
            />
            <Input
              v-model="query"
              :placeholder="t('searchPlaceholder', { name: t(resourceLabelKey(resource)) })"
              class="h-8 pl-8 text-xs"
            />
          </div>
          <Button type="submit" variant="secondary" size="sm" class="h-8">{{ t('search') }}</Button>
        </form>

        <Select v-if="supportsYearFilter" :model-value="year" @update:model-value="onYearChange">
          <SelectTrigger class="h-8 text-xs">
            <SelectValue :placeholder="t('filterYear')" />
          </SelectTrigger>
          <SelectContent>
            <SelectItem v-for="opt in yearOptions" :key="opt.value" :value="opt.value">
              {{ opt.label }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>

      <ScrollArea class="flex-1 min-h-0">
        <div class="space-y-1 p-2.5">
          <div
            v-if="loadingList && items.length === 0"
            class="flex items-center justify-center gap-2 py-12 text-xs text-muted-foreground"
          >
            <Loader2 class="size-4 animate-spin text-primary" />
            <span>{{ t('loadingList') }}</span>
          </div>
          <div
            v-else-if="items.length === 0"
            class="flex flex-col items-center justify-center py-12 text-center"
          >
            <Inbox class="size-8 text-muted-foreground/50 mb-2" />
            <p class="text-xs font-medium">{{ t('noItems') }}</p>
            <p class="text-[11px] text-muted-foreground mt-0.5">
              {{ t('noItemsHint', { name: t(resourceLabelKey(resource)) }) }}
            </p>
          </div>
          <button
            v-for="item in items"
            :key="item.id"
            type="button"
            :class="
              cn(
                'flex w-full items-center justify-between gap-2 rounded-lg border px-3 py-2 text-left transition-colors cursor-pointer',
                selected?.id === item.id
                  ? 'border-primary/60 bg-primary/12 text-foreground'
                  : 'border-transparent hover:bg-accent/60 text-foreground',
              )
            "
            @click="selectItem(item)"
          >
            <div class="min-w-0 flex-1">
              <div class="truncate text-xs font-medium">{{ localizeTitle(item.title) }}</div>
              <div
                class="mt-0.5 flex items-center gap-2 text-[11px] text-muted-foreground font-mono tabular-nums"
              >
                <span>#{{ item.id }}</span>
                <span v-if="item.year">{{ item.year }}</span>
                <span v-if="item.ep != null">EP {{ item.ep }}</span>
              </div>
            </div>
          </button>
        </div>
      </ScrollArea>

      <div v-if="totalPages > 1" class="border-t border-border px-3 pb-2.5">
        <PaginationControl :page="itemPage" :total-pages="totalPages" @update:page="onPageChange" />
      </div>
    </section>

    <!-- 右侧详情面板 -->
    <ScrollArea class="hidden md:block min-w-0 flex-1 bg-background/50">
      <div class="mx-auto max-w-3xl p-6">
        <div
          v-if="loadingDetail"
          class="flex items-center justify-center gap-2 py-24 text-sm text-muted-foreground"
        >
          <Loader2 class="size-4 animate-spin text-primary" />
          <span>{{ t('loadingDetail') }}</span>
        </div>

        <div
          v-else-if="!selected"
          class="flex flex-col items-center justify-center rounded-xl border border-dashed border-border py-24 px-6 text-center"
        >
          <p class="text-sm font-medium">{{ t('selectItem') }}</p>
          <p class="mt-1 text-xs text-muted-foreground">{{ t('selectItemHint') }}</p>
        </div>

        <div v-else class="space-y-5">
          <!-- 详情页头 -->
          <div class="flex flex-wrap items-start justify-between gap-3">
            <div class="space-y-1.5 min-w-0">
              <div class="flex flex-wrap items-center gap-1.5">
                <Badge variant="secondary">{{ t(resourceLabelKey(resource)) }}</Badge>
                <Badge variant="outline" class="font-mono">#{{ selected.id }}</Badge>
                <Badge v-if="selected.nsfw" variant="destructive">
                  <ShieldAlert class="size-3" /> NSFW
                </Badge>
              </div>
              <h1 class="text-xl font-semibold tracking-tight">
                {{ localizeTitle(selected.title) }}
              </h1>
              <p
                v-if="localizeTitle(selected.title) !== selected.title.original.text"
                class="text-xs text-muted-foreground"
              >
                {{ selected.title.original.text }} ({{
                  localizeLanguage(selected.title.original.language)
                }})
              </p>
            </div>

            <div class="flex items-center gap-2">
              <Button size="sm" :disabled="mutating" @click="emit('openEdit', resource, selected)">
                <Pencil class="size-3.5" />
                <span>{{ t('edit') }}</span>
              </Button>
              <Button
                size="sm"
                variant="outline"
                class="text-destructive border-destructive/40 hover:bg-destructive/15"
                :disabled="mutating"
                @click="emit('requestDelete', resource, selected.id, localizeTitle(selected.title))"
              >
                <Trash2 class="size-3.5" />
                <span>{{ t('delete') }}</span>
              </Button>
            </div>
          </div>

          <!-- 基本元数据卡片 -->
          <Card>
            <CardHeader class="pb-2">
              <CardTitle class="text-sm">{{ t('basicInfo') }}</CardTitle>
            </CardHeader>
            <CardContent class="grid gap-3 sm:grid-cols-2 text-xs">
              <template v-if="selectedNovel">
                <div>
                  <span class="text-muted-foreground">{{ ct('dateLabel') }}：</span
                  >{{ selectedNovel.date || t('notRecorded') }}
                </div>
                <div>
                  <span class="text-muted-foreground">{{ t('year') }}：</span
                  >{{ selectedNovel.year ?? t('notRecorded') }}
                </div>
                <div class="sm:col-span-2">
                  <span class="text-muted-foreground">{{ t('authors') }}：</span
                  >{{ selectedNovel.authors.join(' / ') || t('notRecorded') }}
                </div>
              </template>
              <template v-if="selectedMedia">
                <div>
                  <span class="text-muted-foreground">{{ ct('dateLabel') }}：</span
                  >{{ selectedMedia.date || t('notRecorded') }}
                </div>
                <div>
                  <span class="text-muted-foreground">{{ t('year') }}：</span
                  >{{ selectedMedia.year ?? t('notRecorded') }}
                </div>
                <div>
                  <span class="text-muted-foreground">{{ t('platform') }}：</span
                  >{{ selectedMedia.platform || t('notRecorded') }}
                </div>
                <div>
                  <span class="text-muted-foreground">{{ t('workLanguages') }}：</span>
                  {{
                    selectedMedia.languages.map((l) => localizeLanguage(l)).join(' / ') ||
                    t('notRecorded')
                  }}
                </div>
                <div
                  v-if="selectedMedia.tags.length"
                  class="sm:col-span-2 flex flex-wrap gap-1 pt-1"
                >
                  <Badge
                    v-for="tag in selectedMedia.tags"
                    :key="tag"
                    variant="secondary"
                    class="text-[11px]"
                  >
                    {{ tag }}
                  </Badge>
                </div>
              </template>
              <template v-if="selectedEpisode">
                <div>
                  <span class="text-muted-foreground">{{ t('belongsShow') }}：</span>
                  <button
                    type="button"
                    class="text-primary underline-offset-2 hover:underline cursor-pointer font-mono"
                    @click="router.push(`/show/${selectedEpisode.show_id}`)"
                  >
                    #{{ selectedEpisode.show_id }}
                  </button>
                </div>
                <div>
                  <span class="text-muted-foreground">{{ t('type') }}：</span
                  >{{ episodeTypeLabel(selectedEpisode.type) }}
                </div>
                <div>
                  <span class="text-muted-foreground">{{ t('episodeNumber') }}：</span
                  >{{ selectedEpisode.ep }} (sort {{ selectedEpisode.sort }})
                </div>
                <div>
                  <span class="text-muted-foreground">{{ t('airDate') }}：</span
                  >{{ selectedEpisode.airdate || t('notRecorded') }}
                </div>
                <div>
                  <span class="text-muted-foreground">{{ t('duration') }}：</span
                  >{{
                    selectedEpisode.duration != null
                      ? formatDuration(selectedEpisode.duration)
                      : t('notRecorded')
                  }}
                </div>
              </template>
            </CardContent>
          </Card>

          <!-- 简介 -->
          <Card v-if="selected.summary">
            <CardHeader class="pb-2">
              <CardTitle class="text-sm">{{ t('summary') }}</CardTitle>
            </CardHeader>
            <CardContent>
              <p class="whitespace-pre-line text-xs leading-relaxed text-foreground/90">
                {{ localizeTitle(selected.summary) }}
              </p>
            </CardContent>
          </Card>

          <!-- 集合成员 -->
          <Card v-if="definition.collection">
            <CardHeader class="pb-2">
              <CardTitle class="text-sm">{{ t('collectionMembers') }}</CardTitle>
            </CardHeader>
            <CardContent class="space-y-3">
              <p v-if="selectedCollectionGroups.length === 0" class="text-xs text-muted-foreground">
                {{ t('noMembers') }}
              </p>
              <div v-for="[num, ids] in selectedCollectionGroups" :key="num" class="space-y-1.5">
                <div class="text-xs font-medium text-muted-foreground">
                  {{ definition.groupLabel }} {{ num }}
                </div>
                <div class="flex flex-wrap gap-1.5">
                  <Button
                    v-for="id in ids"
                    :key="id"
                    size="xs"
                    variant="outline"
                    @click="
                      definition.memberResource &&
                      router.push(`/${definition.memberResource}/${id}`)
                    "
                  >
                    #{{ id }}
                  </Button>
                </div>
              </div>
            </CardContent>
          </Card>

          <!-- 剧集单集列表 -->
          <Card v-if="resource === 'show'">
            <CardHeader class="flex flex-row items-center justify-between space-y-0 pb-2">
              <CardTitle class="text-sm flex items-center gap-1.5">
                <Layers class="size-4 text-primary" />
                <span>{{ t('episodes') }} ({{ showEpisodesTotal }})</span>
              </CardTitle>
              <Button size="xs" @click="emit('openCreate', 'episode', selected.id)">
                <Plus class="size-3.5" /> {{ t('addEpisode') }}
              </Button>
            </CardHeader>
            <CardContent>
              <div
                v-if="showEpisodesLoading"
                class="flex items-center gap-2 py-6 text-xs text-muted-foreground"
              >
                <Loader2 class="size-4 animate-spin text-primary" /> {{ t('loadingEpisodes') }}
              </div>
              <p v-else-if="showEpisodes.length === 0" class="text-xs text-muted-foreground py-4">
                {{ t('noEpisodes') }}
              </p>
              <div v-else class="space-y-1.5 max-h-80 overflow-y-auto">
                <div
                  v-for="ep in showEpisodes"
                  :key="ep.id"
                  class="flex items-center justify-between gap-2 rounded-lg border border-border bg-background/70 px-3 py-1.5 text-xs"
                >
                  <button
                    type="button"
                    class="flex flex-1 items-center gap-2 text-left min-w-0 cursor-pointer hover:text-primary"
                    @click="router.push(`/episode/${ep.id}`)"
                  >
                    <Badge variant="secondary" class="font-mono text-[10px]"
                      >EP {{ ep.ep ?? ep.sort }}</Badge
                    >
                    <span class="truncate">{{ localizeTitle(ep.title) }}</span>
                  </button>
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    class="text-destructive"
                    @click="emit('requestDelete', 'episode', ep.id, localizeTitle(ep.title))"
                  >
                    <Trash2 class="size-3.5" />
                  </Button>
                </div>
              </div>
            </CardContent>
          </Card>

          <!-- 下载链接 -->
          <Card v-if="selectedNovel || selectedMedia || selectedEpisode">
            <CardHeader class="pb-2">
              <CardTitle class="text-sm">{{ t('downloads') }}</CardTitle>
            </CardHeader>
            <CardContent class="space-y-2">
              <p
                v-if="
                  !(
                    selectedNovel?.downloads.length ||
                    selectedMedia?.downloads.length ||
                    selectedEpisode?.downloads.length
                  )
                "
                class="text-xs text-muted-foreground"
              >
                {{ ct('noDownloads') }}
              </p>
              <div
                v-for="(dl, idx) in selectedNovel?.downloads ??
                selectedMedia?.downloads ??
                selectedEpisode?.downloads ??
                []"
                :key="idx"
                class="flex items-center justify-between gap-2 rounded-lg border border-border bg-background p-2.5 text-xs"
              >
                <div class="min-w-0 space-y-1">
                  <div class="flex flex-wrap items-center gap-1.5">
                    <Badge variant="outline" class="font-mono text-[10px] uppercase">{{
                      dl.type
                    }}</Badge>
                    <Badge :variant="linkVariant(dl.status)" class="text-[10px]">{{
                      dl.status
                    }}</Badge>
                    <span v-if="dl.label" class="font-medium">{{ dl.label }}</span>
                  </div>
                  <p class="truncate font-mono text-[11px] text-muted-foreground">{{ dl.url }}</p>
                </div>
                <div class="flex shrink-0 items-center gap-1">
                  <Button variant="ghost" size="icon-xs" @click="copyUrl(dl.url)">
                    <Copy class="size-3.5" />
                  </Button>
                  <a
                    :href="dl.url"
                    target="_blank"
                    rel="noopener noreferrer"
                    class="inline-flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-accent hover:text-foreground"
                  >
                    <ExternalLink class="size-3.5" />
                  </a>
                </div>
              </div>
            </CardContent>
          </Card>

          <Separator v-if="selectedMedia?.metadata_sources.length" />
          <div v-if="selectedMedia?.metadata_sources.length" class="flex flex-wrap gap-2">
            <a
              v-for="(src, idx) in selectedMedia.metadata_sources"
              :key="idx"
              :href="src.url || undefined"
              target="_blank"
              rel="noopener noreferrer"
              class="inline-flex items-center gap-1.5 rounded-md border border-border bg-card px-2.5 py-1 text-xs hover:border-primary"
            >
              <span class="font-medium">{{ src.provider }}</span>
              <span class="font-mono text-muted-foreground">#{{ src.id }}</span>
              <ExternalLink v-if="src.url" class="size-3 text-muted-foreground" />
            </a>
          </div>
        </div>
      </div>
    </ScrollArea>
  </div>
</template>
