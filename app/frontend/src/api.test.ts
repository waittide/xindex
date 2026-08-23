import { describe, expect, it } from 'vitest'
import { vi } from 'vitest'

import { RESOURCE_APIS } from './api'

describe('API errors', () => {
  it('reports a useful message when a proxy returns HTML', async () => {
    const originalFetch = globalThis.fetch
    globalThis.fetch = vi.fn().mockResolvedValue(
      new Response('<html><title>Bad Gateway</title></html>', {
        status: 502,
        statusText: 'Bad Gateway',
      }),
    ) as typeof fetch
    try {
      await expect(RESOURCE_APIS.novels.list()).rejects.toMatchObject({
        status: 502,
        message: '<html><title>Bad Gateway</title></html>',
      })
    } finally {
      globalThis.fetch = originalFetch
    }
  })
})
