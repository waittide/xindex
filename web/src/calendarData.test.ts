import { describe, expect, it } from 'vitest'

import {
  aggregateDays,
  buildAvailableYears,
  filterCalendarItems,
  progressGrayscalePercent,
  yearSummaryForNsfw,
} from './calendarData'
import type { CalendarItem, CalendarManifest } from './types'

const sampleItems: CalendarItem[] = [
  {
    kind: 'show',
    id: 1,
    date: '2026-04-01',
    year: 2026,
    title: { original: { text: 'Show A', language: 'ja' }, translations: [] },
    nsfw: false,
    progress: 1,
    download_count: 1,
    valid_download_count: 1,
  },
  {
    kind: 'movie',
    id: 2,
    date: '2026-04-01',
    year: 2026,
    title: { original: { text: 'Movie B', language: 'en' }, translations: [] },
    nsfw: true,
    progress: 0,
    download_count: 0,
    valid_download_count: 0,
  },
  {
    kind: 'novel',
    id: 3,
    date: '2026-04-02',
    year: 2026,
    title: { original: { text: 'Novel C', language: 'zh-Hans' }, translations: [] },
    nsfw: false,
    progress: 0.5,
    download_count: 1,
    valid_download_count: 1,
  },
]

describe('calendarData helpers', () => {
  it('filters by nsfw mode (all / safe / only) and resource kind', () => {
    expect(filterCalendarItems(sampleItems, 'all', 'all')).toHaveLength(3)
    expect(filterCalendarItems(sampleItems, 'safe', 'all').map((i) => i.id)).toEqual([1, 3])
    expect(filterCalendarItems(sampleItems, 'only', 'all').map((i) => i.id)).toEqual([2])
    expect(filterCalendarItems(sampleItems, 'all', 'novel').map((i) => i.id)).toEqual([3])
  })

  it('aggregates day buckets with mean progress', () => {
    const map = aggregateDays(sampleItems)
    const apr1 = map.get('2026-04-01')
    expect(apr1?.total).toBe(2)
    expect(apr1?.collected).toBe(1)
    expect(apr1?.progress).toBeCloseTo(0.5)
    expect(progressGrayscalePercent(0)).toBe(100)
    expect(progressGrayscalePercent(0.5)).toBe(50)
    expect(progressGrayscalePercent(1)).toBe(0)
  })

  it('computes year summary per nsfw mode and includes current year in available years', () => {
    const manifest: CalendarManifest = {
      min_date: '2017-10-20',
      max_date: '2022-06-24',
      min_year: 2017,
      max_year: 2022,
      years: [
        {
          year: 2017,
          total: 2,
          collected: 1,
          progress_sum: 1,
          safe_total: 1,
          safe_collected: 0,
          safe_progress_sum: 0,
          nsfw_total: 1,
          nsfw_collected: 1,
          nsfw_progress_sum: 1,
          by_kind: { show: 2 },
        },
      ],
      undated: { total: 0, safe_total: 0, nsfw_total: 0 },
    }
    expect(buildAvailableYears(manifest, 2026)).toEqual([2026, 2017])
    expect(yearSummaryForNsfw(manifest.years[0], 'all').progress).toBeCloseTo(0.5)
    expect(yearSummaryForNsfw(manifest.years[0], 'safe').progress).toBe(0)
    expect(yearSummaryForNsfw(manifest.years[0], 'only').progress).toBe(1)
  })
})
