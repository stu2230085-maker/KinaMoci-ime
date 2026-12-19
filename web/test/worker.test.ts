import { afterEach, expect, test } from 'bun:test'

// Worker の型(@cloudflare/workers-types)は、テストで使う DOM の型とぶつかるので、型を読まずに読み込む
const WORKER: string = '../worker/index'
const worker: unknown = (await import(WORKER)).default

const realFetch = globalThis.fetch
afterEach(() => void (globalThis.fetch = realFetch))

const release = (tag: string) => ({
  tag_name: tag,
  draft: false,
  prerelease: false,
  published_at: '2026-12-18T00:00:00Z',
  html_url: 'https://example.com',
  body: '</script><script>alert(1)</script>',
  assets: [{ name: `KinaMoci-${tag.slice(1)}-setup.exe`, size: 1, download_count: 1, browser_download_url: `https://example.com/${tag}.exe` }],
})

/** Cloudflare の代わりの、最小限の環境 */
function setup(github: (url: string) => Response) {
  const store = new Map<string, string>()
  const waiting: Promise<unknown>[] = []
  const requested: string[] = []
  const assetRequests: Request[] = []
  globalThis.fetch = (async (url: string) => {
    requested.push(url)
    return github(url)
  }) as unknown as typeof fetch
  const env = {
    SITE_DATA: {
      get: async (key: string) => store.get(key) ?? null,
      put: async (key: string, value: string) => void store.set(key, value),
    },
    ASSETS: {
      fetch: async (request: Request) => {
        assetRequests.push(request)
        if (new URL(request.url).pathname !== '/') return new Response('', { status: 404 })
        return new Response('<script type="application/json" id="site-data"></script>', {
          headers: { 'content-type': 'text/html; charset=utf-8', etag: '"a"' },
        })
      },
    },
  }
  const run = worker as {
    fetch(request: Request, env: unknown, ctx: unknown): Promise<Response>
    scheduled(controller: unknown, env: unknown): Promise<void>
  }
  return {
    store,
    requested,
    assetRequests,
    open: async (path = '/') => {
      const request = new Request(`https://example.com${path}`, { headers: { 'if-none-match': '"a"' } })
      const response = await run.fetch(request, env, { waitUntil: (promise: Promise<unknown>) => waiting.push(promise) })
      await Promise.allSettled(waiting)
      return response
    },
    cron: () => run.scheduled({}, env),
  }
}

test('Cron が全部のページを読んで保存し、トップの HTML に安全に入る', async () => {
  const site = setup((url) =>
    Response.json(url.endsWith('page=1') ? Array.from({ length: 100 }, () => release('v0.1.0')) : [release('v0.2.0')]),
  )
  await site.cron()
  expect(site.requested).toHaveLength(2)

  const response = await site.open()
  const html = await response.text()
  expect(html).toStartWith('<script type="application/json" id="site-data">{"downloads":101,')
  expect(html.match(/<\/script>/g)).toHaveLength(1)
  expect(response.headers.get('etag')).toBeNull()
  expect(site.assetRequests[0]!.headers.get('if-none-match')).toBeNull()
})

test('GitHub を読めなかったときは、前の情報を残す', async () => {
  const site = setup(() => new Response('', { status: 403 }))
  site.store.set('releases', '{"downloads":5,"releases":[]}')
  await expect(site.cron()).rejects.toThrow('403')
  expect(await (await site.open()).text()).toContain('"downloads":5')
})

test('まだ情報がないときも表示でき、読みに行くのは続けて 1 回だけ', async () => {
  const site = setup(() => new Response('', { status: 403 }))
  expect((await site.open()).status).toBe(200)
  await site.open()
  expect(site.requested).toHaveLength(1)
})

test('短い URL は、保存した行き先へ 302 で飛ばす', async () => {
  const site = setup(() => Response.json([release('v0.2.0')]))
  await site.cron()
  for (const path of ['/download/windows', '/download/0.2.0/windows']) {
    const response = await site.open(path)
    expect([response.status, response.headers.get('location')]).toEqual([302, 'https://example.com/v0.2.0.exe'])
  }
  expect((await site.open('/download/9.9.9/windows')).status).toBe(404)
  expect(site.requested).toHaveLength(1)
})

test('まだ情報がないときの短い URL は、その場で読み、読めなければリリースのページへ飛ばす', async () => {
  const location = async (github: () => Response) =>
    (await setup(github).open('/download/windows')).headers.get('location')
  expect(await location(() => Response.json([release('v0.2.0')]))).toBe('https://example.com/v0.2.0.exe')
  expect(await location(() => new Response('', { status: 403 }))).toBe(
    'https://github.com/Ya-hari/KinaMoci-ime/releases/latest',
  )
})
