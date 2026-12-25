// Makes the site open without a connection. The network always comes first, so
// what people see is only ever old when they are offline.

const PAGE = '/'
// Enough to find a drive and send proof to it. Signing out deletes all of it.
const SAVED = /^\/api\/(me|site|my\/proofs|groups\/[^/]+|drives\/\d+)$/

/** Saves the current page and the files it uses, and drops files from older versions. */
async function saveSite(res) {
  const html = await res.clone().text()
  const site = await caches.open('site')
  const had = await site.match(PAGE)
  if (had && (await had.text()) === html) return
  const files = [...html.matchAll(/(?:src|href)="(\/[^"]+)"/g)].map((m) => m[1])
  await site.addAll(files)
  for (const css of files.filter((f) => f.endsWith('.css'))) {
    const text = await (await site.match(css)).text()
    const fonts = [...text.matchAll(/url\(([^)]*latin-wght[^)]*)\)/g)].map((m) => new URL(m[1].replace(/["']/g, ''), new URL(css, location.origin)).pathname)
    files.push(...fonts)
    await site.addAll(fonts)
  }
  await site.put(PAGE, res)
  for (const r of await site.keys()) {
    const path = new URL(r.url).pathname
    if (path !== PAGE && !files.includes(path)) await site.delete(r)
  }
}

self.addEventListener('install', (e) => {
  self.skipWaiting()
  e.waitUntil(fetch(PAGE).then(saveSite))
})
self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()))

self.addEventListener('fetch', (e) => {
  const { request } = e
  const url = new URL(request.url)
  if (request.method !== 'GET' || url.origin !== location.origin) return
  if (request.mode === 'navigate' && !url.pathname.startsWith('/api/')) {
    e.respondWith(
      fetch(request).then(
        (res) => {
          // Pages that get shared carry their own title and photo, so those aren't the copy to keep.
          const own = /^\/[pdg]\//.test(url.pathname)
          if (res.ok) e.waitUntil((own ? fetch(PAGE) : Promise.resolve(res.clone())).then(saveSite).catch(() => {}))
          return res
        },
        () => caches.match(PAGE).then((r) => r ?? Response.error()),
      ),
    )
  } else if (SAVED.test(url.pathname)) {
    e.respondWith(
      fetch(request).then(
        (res) => {
          if (res.ok) {
            const copy = res.clone()
            e.waitUntil(caches.open('data').then((c) => c.put(request, copy)))
          }
          return res
        },
        () => caches.match(request).then((r) => r ?? Response.error()),
      ),
    )
  } else if (!url.pathname.startsWith('/api/')) {
    // Built files have a new name whenever they change.
    e.respondWith(caches.match(request).then((r) => r ?? fetch(request)))
  }
})
