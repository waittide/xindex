export type LinkStatus = 'unknown' | 'active' | 'dead'

export interface Platform {
  name: string
  url: string | null
}

export interface NovelDownload {
  type: string
  url: string
  label: string | null
  format: string | null
  status: LinkStatus
  note: string | null
}

export interface Novel {
  id: number
  title: Title
  nsfw: boolean
  year: number | null
  date: string | null
  authors: string[]
  platforms: Platform[]
  summary: Title | null
  downloads: NovelDownload[]
}

export interface OriginalTitle {
  text: string
  language: string
}

export interface Translation {
  text: string
  language: string
}

export interface Title {
  original: OriginalTitle
  translations: Translation[]
}

export interface MetadataSource {
  provider: string
  id: string
  url: string | null
}

export interface MediaDownload {
  type: string
  url: string
  label: string | null
  status: LinkStatus
  audio_languages: string[]
  subtitle_languages: string[]
  note: string | null
}

export interface Images {
  large: string | null
  common: string | null
  medium: string | null
  small: string | null
  grid: string | null
}

export interface Media {
  id: number
  title: Title
  nsfw: boolean
  year: number | null
  languages: string[]
  platform: string | null
  date: string | null
  summary: Title | null
  images: Images | null
  tags: string[]
  metadata_sources: MetadataSource[]
  downloads: MediaDownload[]
}

export type EpisodeType = 'main' | 'special' | 'op' | 'ed' | 'pv' | 'mad' | 'other'

export interface Episode {
  id: number
  show_id: number
  title: Title
  nsfw: boolean
  type: EpisodeType
  sort: number
  ep: number
  airdate: string | null
  duration: number | null
  summary: Title | null
  downloads: MediaDownload[]
}

export interface NovelCollection {
  id: number
  title: Title
  nsfw: boolean
  summary: Title | null
  volumes: Record<string, number[]>
}

export interface MovieCollection {
  id: number
  title: Title
  nsfw: boolean
  summary: Title | null
  installments: Record<string, number[]>
}

export interface ShowCollection {
  id: number
  title: Title
  nsfw: boolean
  summary: Title | null
  seasons: Record<string, number[]>
}

export type LibraryModel =
  | Novel
  | NovelCollection
  | Media
  | MovieCollection
  | ShowCollection
  | Episode

export interface ItemSummary {
  id: number
  year: number | null
  show_id: number | null
  /** 结构化标题（original + translations），供按用户语言本地化显示 */
  title: Title
  /** 单集的集数（仅 episode 有值） */
  ep?: number
  /** 单集的排序值（仅 episode 有值） */
  sort?: number
}

export interface ItemPage {
  items: ItemSummary[]
  page: number
  page_size: number
  total: number
}

export interface Stats {
  total: number
  by_type: Record<string, number>
  by_year: Record<string, number>
}

export interface DeleteResult {
  id: number
}

export type CalendarKind = 'novel' | 'movie' | 'show'
export type CalendarKindFilter = 'all' | CalendarKind
export type NsfwFilter = 'all' | 'safe' | 'only'

export interface CalendarDownload {
  type: string
  url: string
  label?: string | null
  format?: string | null
  status: LinkStatus
  audio_languages?: string[]
  subtitle_languages?: string[]
  note?: string | null
}

export interface CalendarItem {
  kind: CalendarKind
  id: number
  date: string
  year?: number | null
  title: Title
  nsfw: boolean
  progress: number
  download_count: number
  valid_download_count: number
  episode_total?: number
  episode_collected?: number
  authors?: string[]
  platforms?: Platform[]
  platform?: string | null
  languages?: string[]
  images?: Images | null
  tags?: string[]
  summary?: Title | null
  metadata_sources?: MetadataSource[]
  downloads?: CalendarDownload[]
}

export interface CalendarYearSummary {
  year: number
  total: number
  collected: number
  progress_sum: number
  safe_total: number
  safe_collected: number
  safe_progress_sum: number
  nsfw_total: number
  nsfw_collected: number
  nsfw_progress_sum: number
  by_kind: Record<string, number>
}

export interface CalendarUndatedSummary {
  total: number
  safe_total: number
  nsfw_total: number
}

export interface CalendarManifest {
  min_date: string | null
  max_date: string | null
  min_year: number | null
  max_year: number | null
  years: CalendarYearSummary[]
  undated: CalendarUndatedSummary
}

export interface CalendarYearData {
  year: number
  items: CalendarItem[]
}

export const RESOURCE_NAMES = [
  'novel',
  'novelCollection',
  'movie',
  'movieCollection',
  'show',
  'showCollection',
  'episode',
] as const

export type ResourceName = (typeof RESOURCE_NAMES)[number]

export interface ResourceGroup {
  label: string
  primary: ResourceName
  collection: ResourceName
  collectionLabel: string
  episodes?: ResourceName
}

export const RESOURCE_GROUPS: ResourceGroup[] = [
  { label: '小说', primary: 'novel', collection: 'novelCollection', collectionLabel: '集合' },
  { label: '电影', primary: 'movie', collection: 'movieCollection', collectionLabel: '系列' },
  {
    label: '剧集',
    primary: 'show',
    collection: 'showCollection',
    collectionLabel: '系列',
    episodes: 'episode',
  },
]

export interface ResourceDefinition {
  label: string
  singular: string
  statsKey: string
  collection: boolean
  memberResource?: ResourceName
  groupLabel?: string
}

export const RESOURCES: Record<ResourceName, ResourceDefinition> = {
  novel: {
    label: '小说',
    singular: '小说',
    statsKey: 'novel',
    collection: false,
  },
  novelCollection: {
    label: '小说集合',
    singular: '小说集合',
    statsKey: 'novel_collection',
    collection: true,
    memberResource: 'novel',
    groupLabel: '卷号',
  },
  movie: {
    label: '电影',
    singular: '电影',
    statsKey: 'movie',
    collection: false,
  },
  movieCollection: {
    label: '电影系列',
    singular: '电影系列',
    statsKey: 'movie_collection',
    collection: true,
    memberResource: 'movie',
    groupLabel: '作品编号',
  },
  show: {
    label: '剧集',
    singular: '剧集',
    statsKey: 'show',
    collection: false,
  },
  showCollection: {
    label: '剧集系列',
    singular: '剧集系列',
    statsKey: 'show_collection',
    collection: true,
    memberResource: 'show',
    groupLabel: '季号',
  },
  episode: {
    label: '单集',
    singular: '单集',
    statsKey: 'episode',
    collection: false,
    memberResource: 'show',
  },
}
