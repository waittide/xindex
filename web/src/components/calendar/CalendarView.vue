<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  CalendarDays,
  ChevronLeft,
  ChevronRight,
  Columns2,
  LayoutGrid,
  Loader2,
  RefreshCw,
  Square,
} from '@lucide/vue'
import { toast } from 'vue-sonner'
import { cn } from '@/lib/utils'
import {
  aggregateDays,
  buildAvailableYears,
  fetchCalendarManifest,
  fetchCalendarYear,
  filterCalendarItems,
  IS_STATIC_MODE,
  progressGrayscalePercent,
  yearSummaryForNsfw,
} from '@/calendarData'
import { ct, localizedMonths } from '@/calendarI18n'
import { t } from '@/i18n'
import type {
  CalendarItem,
  CalendarKind,
  CalendarKindFilter,
  CalendarManifest,
  NsfwFilter,
} from '@/types'
import CalendarDayPanel from './CalendarDayPanel.vue'
import CalendarMonthCard from './CalendarMonthCard.vue'
import { Badge } from '../ui/badge'
import { Button } from '../ui/button'
import { Progress } from '../ui/progress'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '../ui/select'
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '../ui/sheet'

const props = defineProps<{
  mutating?: boolean
  /** 外部增删改后递增此版本以刷新当前年与全局元数据 */
  refreshVersion?: number
}>()

const emit = defineEmits<{
  createForDate: [kind: CalendarKind, date: string]
  editItem: [item: CalendarItem]
  deleteItem: [item: CalendarItem]
  openInLibrary: [item: CalendarItem]
  manageEpisodes: [item: CalendarItem]
}>()

const route = useRoute()
const router = useRouter()

const now = new Date()
const currentYear = now.getFullYear()
const todayIso = `${currentYear}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`

const manifest = ref<CalendarManifest | null>(null)
const yearItems = ref<CalendarItem[]>([])
const loading = ref(false)
const loadError = ref('')

const initialQueryYear = Number(route.query.year)
const selectedYear = ref<number>(
  Number.isInteger(initialQueryYear) && initialQueryYear >= 1 && initialQueryYear <= 9999
    ? initialQueryYear
    : currentYear,
)
const selectedMonth = ref<number>(selectedYear.value === currentYear ? now.getMonth() + 1 : 1)
const selectedDate = ref<string | null>(
  typeof route.query.date === 'string' && /^d{4}-d{2}-d{2}$/.test(route.query.date)
    ? route.query.date
    : null,
)
const nsfwFilter = ref<NsfwFilter>(
  route.query.nsfw === 'safe' || route.query.nsfw === 'only' ? route.query.nsfw : 'all',
)
const kindFilter = ref<CalendarKindFilter>(
  route.query.kind === 'show' || route.query.kind === 'movie' || route.query.kind === 'novel'
    ? route.query.kind
    : 'all',
)
type LayoutPreference = 'auto' | 'year' | 'month'
const layoutPreference = ref<LayoutPreference>('auto')
const mobileSheetOpen = ref(false)

// 容器剩余宽度监听（真正依据剩余空间决定布局形态：4列年历 / 3列年历 / 2列年历 / 单月大历 + 分栏/抽屉）
const outerRef = ref<HTMLElement>()
const calendarAreaRef = ref<HTMLElement>()
const outerWidth = ref(1280)
const calendarWidth = ref(1200)
let resizeObserver: ResizeObserver | null = null

const isDockedSidePanel = computed(() => outerWidth.value >= 1040)
const showDockedPanel = computed(() => isDockedSidePanel.value && selectedDate.value !== null)

const effectiveLayout = computed<'year-4' | 'year-3' | 'year-2' | 'month'>(() => {
  if (layoutPreference.value === 'month') return 'month'
  const w = calendarWidth.value
  if (layoutPreference.value === 'year') {
    if (w >= 1040) return 'year-4'
    if (w >= 740) return 'year-3'
    if (w >= 480) return 'year-2'
    return 'year-2'
  }
  // auto: 完全根据剩余空间大小决定
  if (w >= 1060) return 'year-4'
  if (w >= 760) return 'year-3'
  if (w >= 520) return 'year-2'
  return 'month'
})

const gridClass = computed(() => {
  switch (effectiveLayout.value) {
    case 'year-4':
      return 'grid-cols-4'
    case 'year-3':
      return 'grid-cols-3'
    case 'year-2':
      return 'grid-cols-2'
    default:
      return 'grid-cols-1'
  }
})

const availableYears = computed(() => buildAvailableYears(manifest.value, currentYear))

const yearSummaryMap = computed(() => {
  const map = new Map<
    number,
    typeof manifest.value extends null ? never : NonNullable<typeof manifest.value>['years'][number]
  >()
  for (const entry of manifest.value?.years ?? []) {
    map.set(entry.year, entry)
  }
  return map
})

const filteredItems = computed(() =>
  filterCalendarItems(yearItems.value, nsfwFilter.value, kindFilter.value),
)

const dayMap = computed(() => aggregateDays(filteredItems.value))

const activeDates = computed(() => [...dayMap.value.keys()].sort())

const selectedBucket = computed(() =>
  selectedDate.value
    ? (dayMap.value.get(selectedDate.value) ?? {
        date: selectedDate.value,
        items: [],
        total: 0,
        collected: 0,
        progress: 0,
      })
    : null,
)

const activeDateIndex = computed(() =>
  selectedDate.value ? activeDates.value.indexOf(selectedDate.value) : -1,
)
const hasPrevDay = computed(() => {
  if (!selectedDate.value || activeDates.value.length === 0) return false
  if (activeDateIndex.value > 0) return true
  if (activeDateIndex.value === -1) return activeDates.value.some((d) => d < selectedDate.value!)
  return false
})
const hasNextDay = computed(() => {
  if (!selectedDate.value || activeDates.value.length === 0) return false
  if (activeDateIndex.value >= 0 && activeDateIndex.value < activeDates.value.length - 1)
    return true
  if (activeDateIndex.value === -1) return activeDates.value.some((d) => d > selectedDate.value!)
  return false
})

const yearProgressStats = computed(() => {
  const list = filteredItems.value
  const total = list.length
  let collected = 0
  let sum = 0
  for (const item of list) {
    if (item.progress > 0) collected += 1
    sum += item.progress
  }
  const progress = total > 0 ? sum / total : 0
  return { total, collected, progress }
})

const monthsList = computed(() => localizedMonths())

const currentYearIndex = computed(() => availableYears.value.indexOf(selectedYear.value))
const canGoPrevYear = computed(
  () => currentYearIndex.value >= 0 && currentYearIndex.value < availableYears.value.length - 1,
)
const canGoNextYear = computed(() => currentYearIndex.value > 0)

let loadGeneration = 0

async function loadAll(forceManifest = false) {
  const gen = ++loadGeneration
  loading.value = true
  loadError.value = ''
  try {
    const [nextManifest, nextYearData] = await Promise.all([
      forceManifest || !manifest.value ? fetchCalendarManifest() : Promise.resolve(manifest.value),
      fetchCalendarYear(selectedYear.value),
    ])
    if (gen !== loadGeneration) return
    manifest.value = nextManifest
    yearItems.value = nextYearData.items
  } catch (err) {
    if (gen !== loadGeneration) return
    const message = err instanceof Error ? err.message : String(err)
    loadError.value = ct('loadCalendarFailed', { message })
    toast.error(loadError.value)
  } finally {
    if (gen === loadGeneration) loading.value = false
  }
}

function syncUrlQuery() {
  const query: Record<string, string> = {}
  if (selectedYear.value !== currentYear) query.year = String(selectedYear.value)
  if (selectedDate.value) query.date = selectedDate.value
  if (nsfwFilter.value !== 'all') query.nsfw = nsfwFilter.value
  if (kindFilter.value !== 'all') query.kind = kindFilter.value
  void router.replace({ path: route.path, query })
}

function selectYear(year: number) {
  if (year === selectedYear.value) return
  selectedYear.value = year
  selectedMonth.value = year === currentYear ? now.getMonth() + 1 : 1
  if (selectedDate.value && !selectedDate.value.startsWith(`${String(year).padStart(4, '0')}-`)) {
    selectedDate.value = null
    mobileSheetOpen.value = false
  }
  syncUrlQuery()
  void loadAll(false)
}

function stepPrevYear() {
  if (!canGoPrevYear.value) return
  const next = availableYears.value[currentYearIndex.value + 1]
  if (next != null) selectYear(next)
}

function stepNextYear() {
  if (!canGoNextYear.value) return
  const next = availableYears.value[currentYearIndex.value - 1]
  if (next != null) selectYear(next)
}

function jumpThisYear() {
  selectYear(currentYear)
  selectedMonth.value = now.getMonth() + 1
}

function selectDate(iso: string) {
  selectedDate.value = iso
  const parsedMonth = Number(iso.slice(5, 7))
  if (parsedMonth >= 1 && parsedMonth <= 12) selectedMonth.value = parsedMonth
  if (!isDockedSidePanel.value) {
    mobileSheetOpen.value = true
  }
  syncUrlQuery()
}

function closeDayPanel() {
  selectedDate.value = null
  mobileSheetOpen.value = false
  syncUrlQuery()
}

function stepPrevDay() {
  if (!selectedDate.value) return
  const list = activeDates.value
  const idx = activeDateIndex.value
  if (idx > 0) {
    selectDate(list[idx - 1]!)
    return
  }
  const prev = [...list].reverse().find((d) => d < selectedDate.value!)
  if (prev) selectDate(prev)
}

function stepNextDay() {
  if (!selectedDate.value) return
  const list = activeDates.value
  const idx = activeDateIndex.value
  if (idx >= 0 && idx < list.length - 1) {
    selectDate(list[idx + 1]!)
    return
  }
  const next = list.find((d) => d > selectedDate.value!)
  if (next) selectDate(next)
}

function stepPrevMonth() {
  if (selectedMonth.value > 1) {
    selectedMonth.value -= 1
  } else if (canGoPrevYear.value) {
    stepPrevYear()
    selectedMonth.value = 12
  }
}

function stepNextMonth() {
  if (selectedMonth.value < 12) {
    selectedMonth.value += 1
  } else if (canGoNextYear.value) {
    stepNextYear()
    selectedMonth.value = 1
  }
}

function yearOptionLabel(year: number): string {
  const summary = yearSummaryMap.value.get(year)
  if (!summary) return `${year}`
  const stats = yearSummaryForNsfw(summary, nsfwFilter.value)
  if (stats.total === 0) return `${year}`
  const pct = Math.round(stats.progress * 100)
  return `${year} · ${stats.total} (${pct}%)`
}

watch([nsfwFilter, kindFilter], () => {
  syncUrlQuery()
})

watch(
  () => props.refreshVersion,
  () => {
    void loadAll(true)
  },
)

watch(isDockedSidePanel, (docked) => {
  if (docked) mobileSheetOpen.value = false
  else if (selectedDate.value) mobileSheetOpen.value = true
})

onMounted(() => {
  resizeObserver = new ResizeObserver((entries) => {
    for (const entry of entries) {
      if (entry.target === outerRef.value) {
        outerWidth.value = entry.contentRect.width
      }
      if (entry.target === calendarAreaRef.value) {
        calendarWidth.value = entry.contentRect.width
      }
    }
  })
  if (outerRef.value) resizeObserver.observe(outerRef.value)
  if (calendarAreaRef.value) resizeObserver.observe(calendarAreaRef.value)
  void loadAll(true)
})

onBeforeUnmount(() => {
  resizeObserver?.disconnect()
})
</script>

<template>
  <div ref="outerRef" class="flex min-h-0 flex-1 flex-col">
    <!-- 控制工具栏 -->
    <div class="shrink-0 border-b border-border bg-card/70 px-4 py-3 backdrop-blur-xs">
      <div class="mx-auto flex max-w-[1680px] flex-wrap items-center justify-between gap-3">
        <!-- 左侧：年份导航与跨度 -->
        <div class="flex flex-wrap items-center gap-2">
          <div class="flex items-center gap-1">
            <Button
              variant="outline"
              size="icon-sm"
              :disabled="!canGoPrevYear || loading"
              :aria-label="ct('prevYear')"
              @click="stepPrevYear"
            >
              <ChevronLeft class="size-4" />
            </Button>

            <Select
              :model-value="String(selectedYear)"
              @update:model-value="(val) => selectYear(Number(val))"
            >
              <SelectTrigger class="h-8 w-44 text-xs font-medium tabular-nums">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem v-for="y in availableYears" :key="y" :value="String(y)">
                  {{ yearOptionLabel(y) }}
                </SelectItem>
              </SelectContent>
            </Select>

            <Button
              variant="outline"
              size="icon-sm"
              :disabled="!canGoNextYear || loading"
              :aria-label="ct('nextYear')"
              @click="stepNextYear"
            >
              <ChevronRight class="size-4" />
            </Button>
          </div>

          <Button
            v-if="selectedYear !== currentYear"
            variant="secondary"
            size="sm"
            class="h-8"
            @click="jumpThisYear"
          >
            {{ ct('thisYear') }}
          </Button>

          <Badge
            v-if="manifest?.min_date && manifest?.max_date"
            variant="outline"
            class="hidden xl:inline-flex font-mono text-[11px] text-muted-foreground"
          >
            {{ ct('yearRange') }}: {{ manifest.min_date }} ~ {{ manifest.max_date }}
          </Badge>
        </div>

        <!-- 右侧：资源类型筛选 + NSFW 三态筛选 + 布局覆盖 + 刷新 -->
        <div class="flex flex-wrap items-center gap-2">
          <!-- 资源类型（小说 / 电影 / 剧集，不含单集） -->
          <div class="inline-flex items-center rounded-lg bg-secondary p-0.5 text-xs">
            <button
              v-for="opt in [
                { id: 'all', label: ct('kindAll') },
                { id: 'show', label: ct('kindShow') },
                { id: 'movie', label: ct('kindMovie') },
                { id: 'novel', label: ct('kindNovel') },
              ] as const"
              :key="opt.id"
              type="button"
              :class="
                cn(
                  'rounded-md px-2.5 py-1 font-medium transition-colors cursor-pointer',
                  kindFilter === opt.id
                    ? 'bg-background text-foreground shadow-xs'
                    : 'text-muted-foreground hover:text-foreground',
                )
              "
              @click="kindFilter = opt.id"
            >
              {{ opt.label }}
            </button>
          </div>

          <!-- NSFW 三态：全部 / 过滤 / 仅 -->
          <div class="inline-flex items-center rounded-lg bg-secondary p-0.5 text-xs">
            <button
              v-for="opt in [
                { id: 'all', label: ct('nsfwAll') },
                { id: 'safe', label: ct('nsfwSafe') },
                { id: 'only', label: ct('nsfwOnly') },
              ] as const"
              :key="opt.id"
              type="button"
              :class="
                cn(
                  'rounded-md px-2.5 py-1 font-medium transition-colors cursor-pointer',
                  nsfwFilter === opt.id
                    ? opt.id === 'only'
                      ? 'bg-destructive/20 text-destructive shadow-xs'
                      : 'bg-background text-foreground shadow-xs'
                    : 'text-muted-foreground hover:text-foreground',
                )
              "
              @click="nsfwFilter = opt.id"
            >
              {{ opt.label }}
            </button>
          </div>

          <!-- 视图布局（默认自适应剩余空间，可手动切换全年/单月） -->
          <div class="inline-flex items-center rounded-lg bg-secondary p-0.5 text-xs">
            <button
              type="button"
              :class="
                cn(
                  'inline-flex items-center gap-1 rounded-md px-2 py-1 font-medium transition-colors cursor-pointer',
                  layoutPreference === 'auto'
                    ? 'bg-background text-foreground shadow-xs'
                    : 'text-muted-foreground hover:text-foreground',
                )
              "
              @click="layoutPreference = 'auto'"
            >
              <Columns2 class="size-3.5" />
              <span class="hidden md:inline">{{ ct('layoutAuto') }}</span>
            </button>
            <button
              type="button"
              :class="
                cn(
                  'inline-flex items-center gap-1 rounded-md px-2 py-1 font-medium transition-colors cursor-pointer',
                  layoutPreference === 'year'
                    ? 'bg-background text-foreground shadow-xs'
                    : 'text-muted-foreground hover:text-foreground',
                )
              "
              @click="layoutPreference = 'year'"
            >
              <LayoutGrid class="size-3.5" />
              <span class="hidden md:inline">{{ ct('layoutYear') }}</span>
            </button>
            <button
              type="button"
              :class="
                cn(
                  'inline-flex items-center gap-1 rounded-md px-2 py-1 font-medium transition-colors cursor-pointer',
                  layoutPreference === 'month'
                    ? 'bg-background text-foreground shadow-xs'
                    : 'text-muted-foreground hover:text-foreground',
                )
              "
              @click="layoutPreference = 'month'"
            >
              <Square class="size-3.5" />
              <span class="hidden md:inline">{{ ct('layoutMonth') }}</span>
            </button>
          </div>

          <Button
            v-if="!IS_STATIC_MODE"
            variant="ghost"
            size="icon-sm"
            :disabled="loading"
            :aria-label="t('refresh')"
            @click="loadAll(true)"
          >
            <RefreshCw class="size-4" :class="loading && 'animate-spin'" />
          </Button>
        </div>
      </div>

      <!-- 年度整理进度摘要 & 黑白->原色图例 -->
      <div
        class="mx-auto mt-3 flex max-w-[1680px] flex-wrap items-center justify-between gap-3 text-xs"
      >
        <div class="flex flex-wrap items-center gap-4">
          <div class="flex items-center gap-1.5">
            <span class="text-muted-foreground">{{ ct('totalResources') }}</span>
            <strong class="tabular-nums text-foreground">{{ yearProgressStats.total }}</strong>
          </div>
          <div class="flex items-center gap-1.5">
            <span class="text-muted-foreground">{{ ct('collectedResources') }}</span>
            <strong class="tabular-nums text-ctp-green">{{ yearProgressStats.collected }}</strong>
          </div>
          <div class="flex items-center gap-2 min-w-44">
            <span class="text-muted-foreground">{{ ct('overallProgress') }}</span>
            <Progress
              :model-value="Math.round(yearProgressStats.progress * 100)"
              color-ramp
              class="w-24"
            />
            <strong class="tabular-nums text-foreground">
              {{ Math.round(yearProgressStats.progress * 1000) / 10 }}%
            </strong>
          </div>
        </div>

        <!-- 黑白 -> 原色图例 -->
        <div class="flex flex-wrap items-center gap-2 text-[11px] text-muted-foreground">
          <span class="inline-flex items-center gap-1">
            <span class="size-3 rounded-xs bg-secondary/50 border border-border" />
            <span>{{ ct('progressLegendEmpty') }}</span>
          </span>
          <span class="inline-flex items-center gap-1.5">
            <span>{{ ct('progressLegendZero') }}</span>
            <span class="inline-flex items-center gap-0.5" aria-hidden="true">
              <span
                v-for="step in [0, 0.25, 0.5, 0.75, 1]"
                :key="step"
                class="size-3 rounded-xs"
                :style="{
                  background: 'linear-gradient(135deg, var(--ctp-accent), var(--green-color))',
                  filter: `grayscale(${progressGrayscalePercent(step)}%)`,
                }"
              />
            </span>
            <span>{{ ct('progressLegendFull') }}</span>
          </span>
        </div>
      </div>
    </div>

    <!-- 主内容区域：左侧自适应日历 + 右侧常驻面板（宽屏） -->
    <div class="flex min-h-0 flex-1 overflow-hidden">
      <div ref="calendarAreaRef" class="min-w-0 flex-1 overflow-y-auto p-4">
        <div class="mx-auto max-w-[1680px] space-y-4">
          <div
            v-if="loading && yearItems.length === 0"
            class="flex items-center justify-center py-24 text-sm text-muted-foreground gap-2"
          >
            <Loader2 class="size-4 animate-spin text-primary" />
            <span>{{ ct('loadingCalendar') }}</span>
          </div>

          <div
            v-else-if="loadError"
            class="flex flex-col items-center justify-center gap-3 rounded-xl border border-destructive/30 bg-destructive/10 py-12 px-6 text-center"
          >
            <p class="text-sm text-destructive">{{ loadError }}</p>
            <Button variant="outline" size="sm" @click="loadAll(true)">{{ t('retry') }}</Button>
          </div>

          <template v-else>
            <!-- 单月模式：带月份切换条 -->
            <div v-if="effectiveLayout === 'month'" class="mx-auto max-w-2xl space-y-3">
              <div class="flex items-center justify-between gap-2">
                <Button variant="outline" size="sm" @click="stepPrevMonth">
                  <ChevronLeft class="size-4" />
                  <span>{{ ct('prevMonth') }}</span>
                </Button>

                <Select
                  :model-value="String(selectedMonth)"
                  @update:model-value="(val) => (selectedMonth = Number(val))"
                >
                  <SelectTrigger class="h-8 w-36 text-xs font-medium">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem
                      v-for="(label, idx) in monthsList"
                      :key="idx"
                      :value="String(idx + 1)"
                    >
                      {{ selectedYear }} · {{ label }}
                    </SelectItem>
                  </SelectContent>
                </Select>

                <Button variant="outline" size="sm" @click="stepNextMonth">
                  <span>{{ ct('nextMonth') }}</span>
                  <ChevronRight class="size-4" />
                </Button>
              </div>

              <CalendarMonthCard
                :year="selectedYear"
                :month="selectedMonth"
                :day-map="dayMap"
                :selected-date="selectedDate"
                :today-iso="todayIso"
                spacious
                :interactive-empty="!IS_STATIC_MODE"
                @select-date="selectDate"
              />
            </div>

            <!-- 全年自适应多列月历网格 -->
            <div v-else :class="cn('grid gap-3.5', gridClass)">
              <CalendarMonthCard
                v-for="m in 12"
                :key="`${selectedYear}-${m}`"
                :year="selectedYear"
                :month="m"
                :day-map="dayMap"
                :selected-date="selectedDate"
                :today-iso="todayIso"
                :interactive-empty="!IS_STATIC_MODE"
                @select-date="selectDate"
              />
            </div>

            <div
              v-if="yearProgressStats.total === 0 && !loading"
              class="flex items-center justify-center gap-2 rounded-xl border border-dashed border-border py-5 text-xs text-muted-foreground"
            >
              <CalendarDays class="size-4" />
              <span>{{ ct('noYearData', { year: selectedYear }) }}</span>
            </div>

            <p
              v-if="manifest && manifest.undated.total > 0"
              class="text-center text-[11px] text-muted-foreground pb-2"
            >
              {{ ct('undatedNote', { count: manifest.undated.total }) }}
            </p>
          </template>
        </div>
      </div>

      <!-- 宽屏右侧常驻当日资源管理面板 -->
      <aside
        v-if="showDockedPanel"
        class="w-[420px] shrink-0 border-l border-border bg-card shadow-sm"
      >
        <CalendarDayPanel
          :date="selectedDate"
          :bucket="selectedBucket"
          :has-prev-day="hasPrevDay"
          :has-next-day="hasNextDay"
          :mutating="mutating"
          show-close
          @close="closeDayPanel"
          @prev-day="stepPrevDay"
          @next-day="stepNextDay"
          @create-for-date="(k, d) => emit('createForDate', k, d)"
          @edit-item="(item) => emit('editItem', item)"
          @delete-item="(item) => emit('deleteItem', item)"
          @open-in-library="(item) => emit('openInLibrary', item)"
          @manage-episodes="(item) => emit('manageEpisodes', item)"
        />
      </aside>
    </div>

    <!-- 中/窄屏侧滑 Sheet 展示当日资源面板 -->
    <Sheet v-if="!isDockedSidePanel" v-model:open="mobileSheetOpen">
      <SheetContent side="right" class="p-0 sm:max-w-md">
        <SheetHeader class="sr-only">
          <SheetTitle>{{ selectedDate ?? ct('dayEmptyTitle') }}</SheetTitle>
          <SheetDescription>{{ ct('dayEmptyHint') }}</SheetDescription>
        </SheetHeader>
        <CalendarDayPanel
          :date="selectedDate"
          :bucket="selectedBucket"
          :has-prev-day="hasPrevDay"
          :has-next-day="hasNextDay"
          :mutating="mutating"
          @close="mobileSheetOpen = false"
          @prev-day="stepPrevDay"
          @next-day="stepNextDay"
          @create-for-date="(k, d) => emit('createForDate', k, d)"
          @edit-item="(item) => emit('editItem', item)"
          @delete-item="(item) => emit('deleteItem', item)"
          @open-in-library="(item) => emit('openInLibrary', item)"
          @manage-episodes="(item) => emit('manageEpisodes', item)"
        />
      </SheetContent>
    </Sheet>
  </div>
</template>
