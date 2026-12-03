<script setup lang="ts">
import { computed } from 'vue'
import { cn } from '@/lib/utils'
import {
  daysInCalendarMonth,
  formatIsoDate,
  monthStartWeekdayOffset,
  progressGrayscalePercent,
  type DayBucket,
} from '@/calendarData'
import { ct, localizedMonths, localizedWeekdays } from '@/calendarI18n'
import { Tooltip, TooltipContent, TooltipTrigger } from '../ui/tooltip'

const props = withDefaults(
  defineProps<{
    year: number
    month: number // 1..12
    dayMap: Map<string, DayBucket>
    selectedDate: string | null
    todayIso: string
    spacious?: boolean
    interactiveEmpty?: boolean
  }>(),
  {
    spacious: false,
    interactiveEmpty: false,
  },
)

const emit = defineEmits<{
  selectDate: [iso: string]
}>()

const monthLabel = computed(() => localizedMonths()[props.month - 1] ?? `${props.month}`)
const weekdays = computed(() => localizedWeekdays())

interface CalendarCell {
  key: string
  day: number | null
  iso: string
  bucket: DayBucket | undefined
}

const cells = computed<CalendarCell[]>(() => {
  const offset = monthStartWeekdayOffset(props.year, props.month)
  const total = daysInCalendarMonth(props.year, props.month)
  const list: CalendarCell[] = []
  for (let i = 0; i < offset; i++) {
    list.push({ key: `pad-${props.month}-${i}`, day: null, iso: '', bucket: undefined })
  }
  for (let d = 1; d <= total; d++) {
    const iso = formatIsoDate(props.year, props.month, d)
    list.push({
      key: iso,
      day: d,
      iso,
      bucket: props.dayMap.get(iso),
    })
  }
  return list
})

const monthStats = computed(() => {
  let total = 0
  let collected = 0
  let progressSum = 0
  for (const cell of cells.value) {
    if (!cell.bucket) continue
    total += cell.bucket.total
    collected += cell.bucket.collected
    progressSum += cell.bucket.progress * cell.bucket.total
  }
  const progress = total > 0 ? progressSum / total : 0
  return { total, collected, progress }
})

function densityLevel(count: number): 1 | 2 | 3 {
  if (count >= 6) return 3
  if (count >= 2) return 2
  return 1
}

function dayCellStyle(bucket: DayBucket) {
  const gray = progressGrayscalePercent(bucket.progress)
  const level = densityLevel(bucket.total)
  // 底层使用鲜活原色渐变，通过 grayscale(100% -> 0%) 实现真正的黑白 -> 原色过渡
  const bg =
    level === 3
      ? 'linear-gradient(135deg, var(--ctp-accent), var(--green-color))'
      : level === 2
        ? 'linear-gradient(135deg, color-mix(in srgb, var(--ctp-accent) 88%, var(--blue)), var(--ctp-accent))'
        : 'linear-gradient(135deg, color-mix(in srgb, var(--ctp-accent) 78%, var(--sky)), color-mix(in srgb, var(--ctp-accent) 92%, var(--base)))'

  return {
    background: bg,
    filter: `grayscale(${gray}%)`,
    opacity: bucket.progress === 0 ? (level === 1 ? '0.62' : level === 2 ? '0.76' : '0.88') : '1',
  }
}

function onCellClick(cell: CalendarCell) {
  if (!cell.day) return
  if (!cell.bucket && !props.interactiveEmpty) return
  emit('selectDate', cell.iso)
}
</script>

<template>
  <section
    :class="
      cn(
        'flex flex-col rounded-xl border border-border bg-card transition-colors',
        spacious ? 'p-4' : 'p-3',
      )
    "
  >
    <header class="mb-2.5 flex items-center justify-between gap-2">
      <div class="flex items-baseline gap-2">
        <h3 :class="cn('font-semibold text-foreground', spacious ? 'text-base' : 'text-sm')">
          {{ monthLabel }}
        </h3>
        <span v-if="monthStats.total > 0" class="text-[11px] tabular-nums text-muted-foreground">
          {{ monthStats.total }}
        </span>
      </div>
      <div v-if="monthStats.total > 0" class="flex items-center gap-1.5">
        <span
          class="inline-block h-1.5 w-10 overflow-hidden rounded-full bg-secondary"
          aria-hidden="true"
        >
          <span
            class="block h-full rounded-full bg-gradient-to-r from-ctp-blue via-primary to-ctp-green transition-all duration-300"
            :style="{
              width: `${Math.max(monthStats.progress > 0 ? 12 : 0, Math.round(monthStats.progress * 100))}%`,
              filter: `grayscale(${progressGrayscalePercent(monthStats.progress)}%)`,
            }"
          />
        </span>
        <span class="text-[11px] font-medium tabular-nums text-muted-foreground">
          {{ Math.round(monthStats.progress * 100) }}%
        </span>
      </div>
    </header>

    <div
      :class="
        cn(
          'grid grid-cols-7 text-center font-medium text-muted-foreground/80',
          spacious ? 'mb-2 gap-1.5 text-xs' : 'mb-1 gap-1 text-[10px]',
        )
      "
    >
      <span v-for="(w, idx) in weekdays" :key="idx">{{ w }}</span>
    </div>

    <div :class="cn('grid grid-cols-7', spacious ? 'gap-1.5' : 'gap-1')">
      <template v-for="cell in cells" :key="cell.key">
        <span v-if="cell.day === null" :class="spacious ? 'min-h-16' : 'aspect-square'" />

        <Tooltip v-else-if="cell.bucket">
          <TooltipTrigger as-child>
            <button
              type="button"
              :aria-label="`${cell.iso} ${cell.bucket.total}`"
              :class="
                cn(
                  'group relative flex flex-col items-center justify-center overflow-hidden rounded-md transition-all cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-ring',
                  spacious ? 'min-h-16 items-start justify-between p-2 text-left' : 'aspect-square',
                  selectedDate === cell.iso
                    ? 'ring-2 ring-foreground ring-offset-1 ring-offset-card scale-[1.03] z-10'
                    : 'hover:scale-[1.04] hover:z-10',
                  todayIso === cell.iso && selectedDate !== cell.iso && 'ring-1 ring-primary/80',
                )
              "
              @click="onCellClick(cell)"
            >
              <!-- 黑白 -> 原色 进度底色层 -->
              <span
                class="pointer-events-none absolute inset-0 rounded-md transition-all duration-300"
                :style="dayCellStyle(cell.bucket)"
              />

              <!-- 内容层（高对比度文字与计数） -->
              <template v-if="spacious">
                <div class="relative z-10 flex w-full items-center justify-between">
                  <span
                    class="text-sm font-semibold tabular-nums"
                    :class="
                      cell.bucket.progress > 0
                        ? 'text-primary-foreground'
                        : 'text-primary-foreground'
                    "
                  >
                    {{ cell.day }}
                  </span>
                  <span
                    class="rounded bg-ctp-crust/35 px-1.5 py-0.5 text-[10px] font-medium tabular-nums text-white"
                  >
                    {{ cell.bucket.total }}
                  </span>
                </div>
                <div
                  class="relative z-10 flex w-full items-center justify-between text-[10px] text-white/90"
                >
                  <span class="tabular-nums"
                    >{{ cell.bucket.collected }}/{{ cell.bucket.total }}</span
                  >
                  <span class="font-semibold tabular-nums"
                    >{{ Math.round(cell.bucket.progress * 100) }}%</span
                  >
                </div>
              </template>

              <template v-else>
                <span
                  class="relative z-10 text-[11px] font-semibold leading-none tabular-nums text-primary-foreground drop-shadow-[0_1px_1px_rgba(0,0,0,0.28)]"
                >
                  {{ cell.day }}
                </span>
                <span
                  v-if="cell.bucket.total > 1"
                  class="relative z-10 mt-0.5 text-[8px] font-medium leading-none tabular-nums text-primary-foreground/90"
                >
                  {{ cell.bucket.total }}
                </span>
              </template>
            </button>
          </TooltipTrigger>
          <TooltipContent>
            <div class="space-y-0.5">
              <div class="font-mono text-xs font-semibold">{{ cell.iso }}</div>
              <div class="text-[11px] text-muted-foreground">
                {{ ct('dayItemsCount', { count: cell.bucket.total }) }} ·
                {{
                  ct('dayCollectedRatio', {
                    collected: cell.bucket.collected,
                    total: cell.bucket.total,
                    pct: Math.round(cell.bucket.progress * 100),
                  })
                }}
              </div>
            </div>
          </TooltipContent>
        </Tooltip>

        <button
          v-else
          type="button"
          :disabled="!interactiveEmpty"
          :class="
            cn(
              'flex flex-col items-center justify-center rounded-md text-muted-foreground/45 transition-colors outline-none',
              spacious
                ? 'min-h-16 items-start justify-start p-2 bg-secondary/25'
                : 'aspect-square bg-secondary/25',
              interactiveEmpty
                ? 'cursor-pointer hover:bg-accent/60 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring'
                : 'cursor-default',
              selectedDate === cell.iso && 'ring-2 ring-primary bg-primary/10 text-foreground',
              todayIso === cell.iso && 'border border-primary/50 text-foreground/80',
            )
          "
          @click="onCellClick(cell)"
        >
          <span :class="cn('tabular-nums', spacious ? 'text-xs font-medium' : 'text-[11px]')">
            {{ cell.day }}
          </span>
        </button>
      </template>
    </div>
  </section>
</template>
