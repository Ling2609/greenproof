import AxeBuilder from '@axe-core/playwright'
import { expect, test } from '@playwright/test'
import { signIn } from './helpers'

const open = ['/', '/signin', '/signup', '/forgot', '/g/kelab-alam-hijau', '/d/1', '/record', '/privacy', '/nope']
const signedIn = ['/', '/account', '/d/1/poster', '/summary', '/groups/new', '/review', '/g/kelab-alam-hijau', '/g/kelab-alam-hijau/new-drive', '/d/1/edit', '/d/1/send']

for (const [name, paths, who] of [
  ['visitor', open, null],
  ['organiser', signedIn, 'organiser'],
] as const) {
  test(`every ${name} page is accessible and fits every screen`, async ({ page, request }) => {
    test.slow()
    const broke: string[] = []
    page.on('pageerror', (e) => broke.push(e.message))
    page.on('console', (m) => m.type() === 'error' && !m.text().includes('404') && broke.push(m.text()))
    if (who) await signIn(page, who)
    const drive = await (await request.get('/api/drives/1')).json()
    for (const path of [...paths, `/p/${drive.wall[0].code}`]) {
      await page.goto(path)
      await page.locator('h1').waitFor()
      const { violations } = await new AxeBuilder({ page }).analyze()
      expect(violations.map((v) => `${path} ${v.id}: ${v.nodes[0].html}`)).toEqual([])
      for (const width of [320, 390, 768, 1280]) {
        await page.setViewportSize({ width, height: 800 })
        const extra = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)
        expect(extra, `${path} at ${width}px`).toBeLessThanOrEqual(0)
      }
    }
    expect(broke).toEqual([])
  })
}
