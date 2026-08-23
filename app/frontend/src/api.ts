import type {
  DeleteResult,
  ItemPage,
  LibraryModel,
  ResourceName,
  Stats,
} from './types'

interface ErrorEnvelope {
  error?: {
    message?: string
    details?: {
      errors?: Array<{ message: string }>
    } | null
  }
}

export class ApiError extends Error {
  readonly status: number

  constructor(status: number, message: string) {
    super(message)
    this.name = 'ApiError'
    this.status = status
  }
}

function parseJson<T>(text: string): T | undefined {
  if (!text) return undefined
  try {
    return JSON.parse(text) as T
  } catch {
    return undefined
  }
}

async function responseError(response: Response): Promise<ApiError> {
  const text = await response.text()
  const payload = parseJson<ErrorEnvelope>(text)
  const issue = payload?.error?.details?.errors?.[0]
  const fallback = text.trim().replace(/\s+/g, ' ').slice(0, 160)
  const summary =
    payload?.error?.message || fallback || `请求失败（${response.status} ${response.statusText}）`
  const message = issue ? `${summary}：${issue.message}` : summary
  return new ApiError(response.status, message)
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  let response: Response
  try {
    response = await fetch(path, {
      ...init,
      headers: init?.body ? { 'content-type': 'application/json', ...init.headers } : init?.headers,
    })
  } catch (error) {
    const detail = error instanceof Error ? `：${error.message}` : ''
    throw new ApiError(0, `网络请求失败${detail}`)
  }
  if (!response.ok) throw await responseError(response)
  const text = await response.text()
  const payload = parseJson<T>(text)
  if (payload === undefined) {
    throw new ApiError(
      response.status,
      `服务返回了非 JSON 响应（${response.status} ${response.statusText}）`,
    )
  }
  return payload
}

export interface ResourceApi<T extends LibraryModel> {
  list(filters?: {
    year?: string
    q?: string
    page?: number
    pageSize?: number
    showId?: number
  }): Promise<ItemPage>
  get(id: number): Promise<T>
  create(data: unknown): Promise<T>
  update(id: number, data: unknown): Promise<T>
  delete(id: number): Promise<DeleteResult>
}

function resourceApi<T extends LibraryModel>(endpoint: string): ResourceApi<T> {
  return {
    list(filters = {}) {
      const query = new URLSearchParams()
      if (filters.year) query.set('year', filters.year)
      if (filters.q) query.set('q', filters.q)
      if (filters.page) query.set('page', String(filters.page))
      if (filters.pageSize) query.set('page_size', String(filters.pageSize))
      if (filters.showId) query.set('show_id', String(filters.showId))
      const suffix = query.size > 0 ? `?${query.toString()}` : ''
      return request<ItemPage>(`${endpoint}${suffix}`)
    },
    get(id) {
      return request<T>(`${endpoint}/${id}`)
    },
    create(data) {
      return request<T>(endpoint, {
        method: 'POST',
        body: JSON.stringify(data),
      })
    },
    update(id, data) {
      return request<T>(`${endpoint}/${id}`, {
        method: 'PUT',
        body: JSON.stringify(data),
      })
    },
    delete(id) {
      return request<DeleteResult>(`${endpoint}/${id}`, {
        method: 'DELETE',
      })
    },
  }
}

export const RESOURCE_APIS: Record<ResourceName, ResourceApi<LibraryModel>> = {
  novels: resourceApi('/api/novels'),
  novelCollections: resourceApi('/api/novel-collections'),
  movies: resourceApi('/api/movies'),
  movieCollections: resourceApi('/api/movie-collections'),
  shows: resourceApi('/api/shows'),
  showCollections: resourceApi('/api/show-collections'),
  episodes: resourceApi('/api/episodes'),
}

export function getStats(): Promise<Stats> {
  return request<Stats>('/api/stats')
}
