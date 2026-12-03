<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import {
  BookOpen,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Copy,
  Download,
  ExternalLink,
  Film,
  Layers,
  Pencil,
  Plus,
  Search,
  ShieldAlert,
  Trash2,
  Tv,
  X,
} from '@lucide/vue'
import { toast } from 'vue-sonner'
import { cn } from '@/lib/utils'
import { IS_STATIC_MODE, progressGrayscalePercent, type DayBucket } from '@/calendarData'
import { ct } from '@/calendarI18n'
import { localizeLanguage, localizeTitle, t } from '@/i18n'
import type { CalendarItem, CalendarKind } from '@/types'
import { Badge } from '../ui/badge'
import { Button } from '../ui/button'
import { Input } from '../ui/input'
import { Popover, PopoverContent, PopoverTrigger } from '../ui/popover'
import { Progress } from '../ui/progress'
import { ScrollArea } from '../ui/scroll-area'
import { Separator } from '../ui/separator'

const props = defineProps<{
  date: string | null
  bucket: DayBucket | null
  hasPrevDay: boolean
  hasNextDay: boolean
  showClose?: boolean
  mutating?: boolean
}>()

const emit = defineEmits<{
  close: []
  prevDay: []
  nextDay: []
  createForDate: [kind: CalendarKind, date: string]
  editItem: [item: CalendarItem]
  deleteItem: [item: CalendarItem]
  openInLibrary: [item: CalendarItem]
  manageEpisodes: [item: CalendarItem]
}>()

const search = ref('')
const expandedKey = ref<string | null>(null)
const addMenuOpen = ref(false)

watch(
  () => props.date,
  () => {
    search.value = ''
    expandedKey.value = null
  },
)

function itemKey(item: CalendarItem): string {
  return `${item.kind}-${item.id}`
}

const filteredItems = computed(() => {
  const list = props.bucket?.items ?? []
  const kw = search.value.trim().toLowerCase()
  if (!kw) return list
  return list.filter((item) => {
    const localized = localizeTitle(item.title).toLowerCase()
    const orig = item.title.original.text.toLowerCase()
    const tags = (item.tags ?? []).join(' ').toLowerCase()
    return (
      localized.includes(kw) || orig.includes(kw) || tags.includes(kw) || String(item.id) === kw
    )
  })
})

function kindIcon(kind: CalendarKind) {
  if (kind === 'novel') return BookOpen
  if (kind === 'movie') return Film
  return Tv
}

function kindLabel(kind: CalendarKind): string {
  if (kind === 'novel') return ct('kindNovel')
  if (kind === 'movie') return ct('kindMovie')
  return ct('kindShow')
}

function kindGradient(kind: CalendarKind): string {
  if (kind === 'novel') return 'from-ctp-peach via-ctp-yellow to-ctp-green'
  if (kind === 'movie') return 'from-ctp-blue via-ctp-mauve to-ctp-pink'
  return 'from-ctp-teal via-primary to-ctp-blue'
}

function coverUrl(item: CalendarItem): string | null {
  return (
    item.images?.medium ||
    item.images?.common ||
    item.images?.large ||
    item.images?.small ||
    item.images?.grid ||
    null
  )
}

function toggleExpand(item: CalendarItem) {
  const key = itemKey(item)
  expandedKey.value = expandedKey.value === key ? null : key
}

function linkStatusVariant(status: string): 'success' | 'destructive' | 'secondary' {
  if (status === 'active') return 'success'
  if (status === 'dead') return 'destructive'
  return 'secondary'
}

function linkStatusText(status: string): string {
  if (status === 'active') return t('active')
  if (status === 'dead') return t('dead')
  return t('statusUnknown')
}

async function copyUrl(url: string) {
  try {
    await navigator.clipboard.writeText(url)
    toast.success(ct('linkCopied'))
  } catch {
    toast.error(url)
  }
}

function triggerCreate(kind: CalendarKind) {
  if (!props.date) return
  addMenuOpen.value = false
  emit('createForDate', kind, props.date)
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col bg-card text-card-foreground">
    <!-- 顶部日期栏 -->
    <div class="flex shrink-0 flex-col gap-3 border-b border-border px-4 py-3.5">
      <div class="flex items-center justify-between gap-2">
        <div class="flex items-center gap-1.5 min-w-0">
          <Button
            variant="ghost"
            size="icon-xs"
            :disabled="!hasPrevDay"
            :aria-label="ct('prevDay')"
            @click="emit('prevDay')"
          >
            <ChevronLeft class="size-4" />
          </Button>
          <div class="min-w-0">
            <h2 class="truncate font-mono text-base font-semibold tracking-tight">
              {{ date ?? ct('dayEmptyTitle') }}
            </h2>
          </div>
          <Button
            variant="ghost"
            size="icon-xs"
            :disabled="!hasNextDay"
            :aria-label="ct('nextDay')"
            @click="emit('nextDay')"
          >
            <ChevronRight class="size-4" />
          </Button>
        </div>

        <div class="flex items-center gap-1.5">
          <Popover v-if="!IS_STATIC_MODE && date" v-model:open="addMenuOpen">
            <PopoverTrigger as-child>
              <Button size="xs" :disabled="mutating">
                <Plus class="size-3.5" />
                <span>{{ ct('addForDate') }}</span>
              </Button>
            </PopoverTrigger>
            <PopoverContent align="end" class="w-40 p-1">
              <button
                type="button"
                class="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-xs hover:bg-accent cursor-pointer"
                @click="triggerCreate('show')"
              >
                <Tv class="size-3.5 text-primary" />
                <span>{{ ct('kindShow') }}</span>
              </button>
              <button
                type="button"
                class="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-xs hover:bg-accent cursor-pointer"
                @click="triggerCreate('movie')"
              >
                <Film class="size-3.5 text-ctp-blue" />
                <span>{{ ct('kindMovie') }}</span>
              </button>
              <button
                type="button"
                class="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-xs hover:bg-accent cursor-pointer"
                @click="triggerCreate('novel')"
              >
                <BookOpen class="size-3.5 text-ctp-peach" />
                <span>{{ ct('kindNovel') }}</span>
              </button>
            </PopoverContent>
          </Popover>

          <Button
            v-if="showClose"
            variant="ghost"
            size="icon-xs"
            :aria-label="ct('closePanel')"
            @click="emit('close')"
          >
            <X class="size-4" />
          </Button>
        </div>
      </div>

      <!-- 当日整理进度汇总 -->
      <div v-if="bucket && bucket.total > 0" class="space-y-1.5">
        <div class="flex items-center justify-between text-xs text-muted-foreground">
          <span>{{ ct('dayItemsCount', { count: bucket.total }) }}</span>
          <span class="font-medium tabular-nums text-foreground">
            {{
              ct('dayCollectedRatio', {
                collected: bucket.collected,
                total: bucket.total,
                pct: Math.round(bucket.progress * 100),
              })
            }}
          </span>
        </div>
        <Progress :model-value="Math.round(bucket.progress * 100)" color-ramp />
      </div>

      <!-- 当日内检索 -->
      <div v-if="bucket && bucket.total > 3" class="relative">
        <Search
          class="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground"
        />
        <Input v-model="search" :placeholder="ct('searchInDay')" class="h-8 pl-8 text-xs" />
      </div>
    </div>

    <!-- 主列表区域 -->
    <ScrollArea class="flex-1 min-h-0">
      <div class="space-y-2.5 p-4">
        <div
          v-if="!date"
          class="flex flex-col items-center justify-center rounded-xl border border-dashed border-border py-14 px-6 text-center"
        >
          <p class="text-sm font-medium text-foreground">{{ ct('dayEmptyTitle') }}</p>
          <p class="mt-1 text-xs text-muted-foreground leading-relaxed">{{ ct('dayEmptyHint') }}</p>
        </div>

        <div
          v-else-if="filteredItems.length === 0"
          class="flex flex-col items-center justify-center rounded-xl border border-dashed border-border py-12 px-6 text-center"
        >
          <p class="text-xs text-muted-foreground">{{ ct('dayNoRelease') }}</p>
        </div>

        <article
          v-for="item in filteredItems"
          :key="itemKey(item)"
          :class="
            cn(
              'overflow-hidden rounded-xl border bg-background/70 transition-all',
              expandedKey === itemKey(item)
                ? 'border-primary/60 shadow-sm'
                : 'border-border hover:border-primary/35',
            )
          "
        >
          <!-- 资源卡片摘要头（点击展开详情） -->
          <div
            role="button"
            tabindex="0"
            class="flex gap-3 p-3 cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-xl"
            @click="toggleExpand(item)"
            @keydown.enter.prevent="toggleExpand(item)"
            @keydown.space.prevent="toggleExpand(item)"
          >
            <!-- 黑白 -> 原色 进度视觉徽章/封面 -->
            <div
              class="relative size-14 shrink-0 overflow-hidden rounded-lg border border-border/60 transition-all duration-300"
              :style="{ filter: `grayscale(${progressGrayscalePercent(item.progress)}%)` }"
            >
              <img
                v-if="coverUrl(item)"
                :src="coverUrl(item)!"
                alt=""
                class="size-full object-cover"
                loading="lazy"
              />
              <div
                v-else
                :class="
                  cn(
                    'flex size-full flex-col items-center justify-center bg-gradient-to-br text-white',
                    kindGradient(item.kind),
                  )
                "
              >
                <component :is="kindIcon(item.kind)" class="size-5 drop-shadow-xs" />
                <span class="mt-0.5 text-[9px] font-bold tabular-nums drop-shadow-xs">
                  {{ Math.round(item.progress * 100) }}%
                </span>
              </div>
            </div>

            <div class="min-w-0 flex-1 space-y-1">
              <div class="flex flex-wrap items-center gap-1.5">
                <Badge variant="secondary" class="px-1.5 py-0 text-[10px]">
                  {{ kindLabel(item.kind) }}
                </Badge>
                <Badge v-if="item.progress >= 1" variant="success" class="px-1.5 py-0 text-[10px]">
                  <CheckCircle2 class="size-2.5" />
                  {{ ct('progressDone') }}
                </Badge>
                <Badge
                  v-else-if="item.progress > 0"
                  variant="warning"
                  class="px-1.5 py-0 text-[10px]"
                >
                  {{ ct('progressPartial', { pct: Math.round(item.progress * 100) }) }}
                </Badge>
                <Badge
                  v-else
                  variant="outline"
                  class="px-1.5 py-0 text-[10px] text-muted-foreground"
                >
                  {{ ct('progressNone') }}
                </Badge>
                <Badge v-if="item.nsfw" variant="destructive" class="px-1.5 py-0 text-[10px]">
                  <ShieldAlert class="size-2.5" />
                  NSFW
                </Badge>
              </div>

              <h3 class="truncate text-sm font-semibold text-foreground leading-snug">
                {{ localizeTitle(item.title) }}
              </h3>

              <p
                v-if="localizeTitle(item.title) !== item.title.original.text"
                class="truncate text-[11px] text-muted-foreground"
              >
                {{ item.title.original.text }}
              </p>

              <div
                class="flex flex-wrap items-center gap-x-2.5 gap-y-0.5 text-[11px] text-muted-foreground"
              >
                <span v-if="item.platform">{{ item.platform }}</span>
                <span v-if="item.authors?.length">{{ item.authors.join(' / ') }}</span>
                <span v-if="item.episode_total" class="tabular-nums">
                  {{
                    ct('episodeProgress', {
                      collected: item.episode_collected ?? 0,
                      total: item.episode_total,
                    })
                  }}
                </span>
                <span
                  v-if="item.download_count > 0"
                  class="inline-flex items-center gap-0.5 text-ctp-green"
                >
                  <Download class="size-3" />
                  {{ item.valid_download_count }}/{{ item.download_count }}
                </span>
              </div>
            </div>
          </div>

          <!-- 展开详情 + 管理操作 -->
          <div
            v-if="expandedKey === itemKey(item)"
            class="border-t border-border bg-card/60 px-3.5 py-3 space-y-3"
          >
            <!-- 管理操作栏（仅服务端模式） -->
            <div v-if="!IS_STATIC_MODE" class="flex flex-wrap items-center gap-1.5">
              <Button
                size="xs"
                variant="default"
                :disabled="mutating"
                @click="emit('editItem', item)"
              >
                <Pencil class="size-3" />
                <span>{{ t('edit') }}</span>
              </Button>
              <Button
                v-if="item.kind === 'show'"
                size="xs"
                variant="secondary"
                :disabled="mutating"
                @click="emit('manageEpisodes', item)"
              >
                <Layers class="size-3" />
                <span>{{ ct('manageEpisodes') }}</span>
              </Button>
              <Button size="xs" variant="outline" @click="emit('openInLibrary', item)">
                <ExternalLink class="size-3" />
                <span>{{ ct('openInLibrary') }}</span>
              </Button>
              <Button
                size="xs"
                variant="ghost"
                class="ml-auto text-destructive hover:bg-destructive/15 hover:text-destructive"
                :disabled="mutating"
                @click="emit('deleteItem', item)"
              >
                <Trash2 class="size-3" />
                <span>{{ t('delete') }}</span>
              </Button>
            </div>

            <!-- 简介 -->
            <div v-if="item.summary" class="space-y-1">
              <div class="text-[11px] font-medium text-muted-foreground">{{ t('summary') }}</div>
              <p
                class="whitespace-pre-line text-xs leading-relaxed text-foreground/90 max-h-40 overflow-y-auto"
              >
                {{ localizeTitle(item.summary) }}
              </p>
            </div>

            <!-- 标签与语言 -->
            <div v-if="item.tags?.length || item.languages?.length" class="flex flex-wrap gap-1">
              <Badge
                v-for="lang in item.languages ?? []"
                :key="'lang-' + lang"
                variant="info"
                class="text-[10px]"
              >
                {{ localizeLanguage(lang) }}
              </Badge>
              <Badge
                v-for="tag in (item.tags ?? []).slice(0, 14)"
                :key="'tag-' + tag"
                variant="secondary"
                class="text-[10px]"
              >
                {{ tag }}
              </Badge>
            </div>

            <!-- 小说发布平台 -->
            <div v-if="item.platforms?.length" class="space-y-1">
              <div class="text-[11px] font-medium text-muted-foreground">{{ t('platforms') }}</div>
              <div class="flex flex-wrap gap-1.5">
                <a
                  v-for="(plat, idx) in item.platforms"
                  :key="idx"
                  :href="plat.url || undefined"
                  target="_blank"
                  rel="noopener noreferrer"
                  class="inline-flex items-center gap-1 rounded-md border border-border bg-background px-2 py-0.5 text-xs hover:border-primary"
                >
                  <span>{{ plat.name }}</span>
                  <ExternalLink v-if="plat.url" class="size-3 text-muted-foreground" />
                </a>
              </div>
            </div>

            <!-- 元数据来源 -->
            <div v-if="item.metadata_sources?.length" class="space-y-1">
              <div class="text-[11px] font-medium text-muted-foreground">
                {{ t('metadataSources') }}
              </div>
              <div class="flex flex-wrap gap-1.5">
                <a
                  v-for="(src, idx) in item.metadata_sources"
                  :key="idx"
                  :href="src.url || undefined"
                  target="_blank"
                  rel="noopener noreferrer"
                  class="inline-flex items-center gap-1 rounded-md border border-border bg-background px-2 py-0.5 text-xs text-foreground hover:border-primary"
                >
                  <span class="font-medium">{{ src.provider }}</span>
                  <span class="font-mono text-[11px] text-muted-foreground">#{{ src.id }}</span>
                  <ExternalLink v-if="src.url" class="size-3 text-muted-foreground" />
                </a>
              </div>
            </div>

            <!-- 下载链接 -->
            <div class="space-y-1.5">
              <div class="text-[11px] font-medium text-muted-foreground">{{ t('downloads') }}</div>
              <div v-if="!item.downloads?.length" class="text-xs text-muted-foreground">
                {{ ct('noDownloads') }}
              </div>
              <div v-else class="space-y-1.5">
                <div
                  v-for="(dl, idx) in item.downloads"
                  :key="idx"
                  class="flex items-start justify-between gap-2 rounded-lg border border-border bg-background p-2 text-xs"
                >
                  <div class="min-w-0 flex-1 space-y-1">
                    <div class="flex flex-wrap items-center gap-1.5">
                      <Badge variant="outline" class="px-1.5 py-0 text-[10px] font-mono uppercase">
                        {{ dl.type }}
                      </Badge>
                      <Badge
                        :variant="linkStatusVariant(dl.status)"
                        class="px-1.5 py-0 text-[10px]"
                      >
                        {{ linkStatusText(dl.status) }}
                      </Badge>
                      <span v-if="dl.label" class="font-medium text-foreground">{{
                        dl.label
                      }}</span>
                      <span v-if="dl.format" class="text-[10px] text-muted-foreground">{{
                        dl.format
                      }}</span>
                    </div>
                    <p class="truncate font-mono text-[11px] text-muted-foreground">{{ dl.url }}</p>
                    <div
                      v-if="dl.note || dl.audio_languages?.length || dl.subtitle_languages?.length"
                      class="flex flex-wrap gap-1.5 text-[10px] text-muted-foreground"
                    >
                      <span v-if="dl.audio_languages?.length">
                        音: {{ dl.audio_languages.map((l) => localizeLanguage(l)).join('/') }}
                      </span>
                      <span v-if="dl.subtitle_languages?.length">
                        字: {{ dl.subtitle_languages.map((l) => localizeLanguage(l)).join('/') }}
                      </span>
                      <span v-if="dl.note">{{ dl.note }}</span>
                    </div>
                  </div>
                  <div class="flex shrink-0 items-center gap-1">
                    <Button
                      variant="ghost"
                      size="icon-xs"
                      :aria-label="ct('copyLink')"
                      @click="copyUrl(dl.url)"
                    >
                      <Copy class="size-3.5" />
                    </Button>
                    <a
                      :href="dl.url"
                      target="_blank"
                      rel="noopener noreferrer"
                      class="inline-flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-accent hover:text-foreground"
                      :aria-label="t('open')"
                    >
                      <ExternalLink class="size-3.5" />
                    </a>
                  </div>
                </div>
              </div>
            </div>

            <Separator v-if="IS_STATIC_MODE" />
            <p v-if="IS_STATIC_MODE" class="text-[11px] text-muted-foreground">
              {{ ct('readOnlyHint') }}
            </p>
          </div>
        </article>
      </div>
    </ScrollArea>
  </div>
</template>
