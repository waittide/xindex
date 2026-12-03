import type {
  CalendarItem,
  CalendarKindFilter,
  CalendarManifest,
  CalendarYearData,
  CalendarYearSummary,
  NsfwFilter,
} from './types'

export const IS_STATIC_MODE = import.meta.env.VITE_APP_MODE === 'static'

export interface DayBucket {
  date: string
  items: CalendarItem[]
  total: number
  collected: number
  /** 当日整体整理进度 [0, 1]：0 为黑白，1 为完整原色 */
  progress: number
}

function staticUrl(path: string): string {
  const base = import.meta.env.BASE_URL || '/'
  const prefix = base.endsWith('/') ? base : `${base}/`
  return `${prefix}data/${path.replace(/^\//, '')}`
}

async function fetchJson<T>(url: string, allow404Fallback?: T): Promise<T> {
  const response = await fetch(url)
  if (response.status === 404 && allow404Fallback !== undefined) {
    return allow404Fallback
  }
  if (!response.ok) {
    throw new Error(`HTTP ${response.status} ${response.statusText}`)
  }
  return (await response.json()) as T
}

export async function fetchCalendarManifest(): Promise<CalendarManifest> {
  const url = IS_STATIC_MODE ? staticUrl('manifest.json') : '/api/calendar/meta'
  return fetchJson<CalendarManifest>(url)
}

export async function fetchCalendarYear(year: number): Promise<CalendarYearData> {
  const url = IS_STATIC_MODE ? staticUrl(`years/${year}.json`) : `/api/calendar/${year}`
  return fetchJson<CalendarYearData>(url, { year, items: [] })
}

export function clampProgress(value: number): number {
  if (!Number.isFinite(value)) return 0
  return Math.min(1, Math.max(0, value))
}

/** 进度 [0, 1] -> CSS grayscale 百分比 [100, 0]（0% 整理为全黑白，100% 整理为纯原色）。 */
export function progressGrayscalePercent(progress: number): number {
  return Math.round((1 - clampProgress(progress)) * 100)
}

export function filterCalendarItems(
  items: CalendarItem[],
  nsfwFilter: NsfwFilter,
  kindFilter: CalendarKindFilter,
): CalendarItem[] {
  return items.filter((item) => {
    if (nsfwFilter === 'safe' && item.nsfw) return false
    if (nsfwFilter === 'only' && !item.nsfw) return false
    if (kindFilter !== 'all' && item.kind !== kindFilter) return false
    return true
  })
}

export function aggregateDays(items: CalendarItem[]): Map<string, DayBucket> {
  const map = new Map<string, DayBucket>()
  for (const item of items) {
    const p = clampProgress(item.progress)
    let bucket = map.get(item.date)
    if (!bucket) {
      bucket = { date: item.date, items: [], total: 0, collected: 0, progress: 0 }
      map.set(item.date, bucket)
    }
    bucket.items.push(item)
    bucket.total += 1
    if (p > 0) bucket.collected += 1
    bucket.progress += p
  }
  for (const bucket of map.values()) {
    bucket.progress = bucket.total > 0 ? clampProgress(bucket.progress / bucket.total) : 0
  }
  return map
}

export function yearSummaryForNsfw(
  summary: CalendarYearSummary | undefined,
  nsfwFilter: NsfwFilter,
): { total: number; collected: number; progress: number } {
  if (!summary) return { total: 0, collected: 0, progress: 0 }
  if (nsfwFilter === 'safe') {
    return {
      total: summary.safe_total,
      collected: summary.safe_collected,
      progress:
        summary.safe_total > 0 ? clampProgress(summary.safe_progress_sum / summary.safe_total) : 0,
    }
  }
  if (nsfwFilter === 'only') {
    return {
      total: summary.nsfw_total,
      collected: summary.nsfw_collected,
      progress:
        summary.nsfw_total > 0 ? clampProgress(summary.nsfw_progress_sum / summary.nsfw_total) : 0,
    }
  }
  return {
    total: summary.total,
    collected: summary.collected,
    progress: summary.total > 0 ? clampProgress(summary.progress_sum / summary.total) : 0,
  }
}

/** 构造可选年份列表（降序）：以全库 min_year..max_year 中有数据的年份为主，并确保默认今年可选。 */
export function buildAvailableYears(
  manifest: CalendarManifest | null,
  currentYear: number = new Date().getFullYear(),
): number[] {
  const set = new Set<number>([currentYear])
  if (manifest) {
    for (const entry of manifest.years) {
      set.add(entry.year)
    }
  }
  return [...set].sort((a, b) => b - a)
}

export function daysInCalendarMonth(year: number, month: number): number {
  return new Date(Date.UTC(year, month, 0)).getUTCDate()
}

/** 某月 1 号距周一的偏移量（周一=0 .. 周日=6）。 */
export function monthStartWeekdayOffset(year: number, month: number): number {
  const weekday = new Date(Date.UTC(year, month - 1, 1)).getUTCDay()
  return (weekday + 6) % 7
}

export function formatIsoDate(year: number, month: number, day: number): string {
  return `${String(year).padStart(4, '0')}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`
}
