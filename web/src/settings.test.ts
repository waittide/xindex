import { beforeEach, describe, expect, it, vi } from 'vitest'

import { loadSettings, saveSettings, translateText } from './settings'

const STORAGE_KEY = 'xindex-settings'

function fakeStorage(initial: Record<string, string> = {}) {
  const store = new Map(Object.entries(initial))
  Object.defineProperty(globalThis, 'localStorage', {
    configurable: true,
    value: {
      getItem: (key: string) => store.get(key) ?? null,
      setItem: (key: string, value: string) => void store.set(key, value),
      removeItem: (key: string) => void store.delete(key),
      clear: () => store.clear(),
      key: (index: number) => [...store.keys()][index] ?? null,
      get length() {
        return store.size
      },
    } satisfies Storage,
  })
  return store
}

beforeEach(() => {
  fakeStorage()
})

describe('settings 存储迁移', () => {
  it('把旧结构的 endpoint/key/model 迁移进 values 且保留 enabled', () => {
    fakeStorage({
      [STORAGE_KEY]: JSON.stringify({
        translation: [
          {
            id: 'openai',
            label: 'OpenAI',
            enabled: true,
            endpoint: 'https://example.com/v1',
            key: 'sk-legacy',
            model: 'gpt-4o',
          },
        ],
        metadata: {
          novels: [
            {
              id: 'bangumi',
              label: 'Bangumi',
              enabled: true,
              endpoint: 'https://bgm.example',
              key: 'tok-legacy',
            },
          ],
          movies: [],
          shows: [],
        },
      }),
    })
    const settings = loadSettings()
    expect(settings.providers.openai).toEqual({
      enabled: true,
      categories: {},
      values: {
        endpoint: 'https://example.com/v1',
        key: 'sk-legacy',
        model: 'gpt-4o',
      },
    })
    expect(settings.providers.bangumi).toEqual({
      enabled: false,
      categories: { novels: true },
      values: { endpoint: 'https://bgm.example', key: 'tok-legacy' },
    })
  })

  it('新结构可原样存取（含元数据的分类开关）', () => {
    saveSettings({
      providers: {
        deepl: { enabled: true, categories: {}, values: { key: 'k' } },
        bangumi: { enabled: false, categories: { movies: true }, values: {} },
      },
    })
    expect(loadSettings().providers.deepl).toEqual({
      enabled: true,
      categories: {},
      values: { key: 'k' },
    })
    expect(loadSettings().providers.bangumi).toEqual({
      enabled: false,
      categories: { movies: true },
      values: {},
    })
  })

  it('首次运行给出默认启用项（MyMemory 与 Bangumi 三分类）', () => {
    const settings = loadSettings()
    expect(settings.providers.mymemory?.enabled).toBe(true)
    expect(settings.providers.bangumi?.categories).toEqual({
      novels: true,
      movies: true,
      shows: true,
    })
  })
})

describe('translateText', () => {
  it('从新存储读取配置值并原样发给 /api/translate', async () => {
    fakeStorage({
      [STORAGE_KEY]: JSON.stringify({
        providers: {
          openai: {
            enabled: true,
            categories: {},
            values: { endpoint: 'https://e/v1', key: 'k', model: 'm' },
          },
        },
      }),
    })
    const originalFetch = globalThis.fetch
    const mock = vi
      .fn()
      .mockResolvedValue(new Response(JSON.stringify({ text: '你好' }), { status: 200 }))
    globalThis.fetch = mock as typeof fetch
    try {
      const out = await translateText('hi', 'zh', 'openai')
      expect(out).toBe('你好')
      const body = JSON.parse(String((mock.mock.calls[0]![1] as RequestInit).body))
      expect(body).toMatchObject({
        provider: 'openai',
        text: 'hi',
        target: 'zh',
        endpoint: 'https://e/v1',
        key: 'k',
        model: 'm',
      })
    } finally {
      globalThis.fetch = originalFetch
    }
  })
})
