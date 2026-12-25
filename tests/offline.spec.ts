import { expect, test, type Page } from '@playwright/test'
import { signIn } from './helpers'

async function fill(page: Page, amount: string, photo: string) {
  await page.getByLabel('How many trees?').fill(amount)
  await page.getByLabel('Photo', { exact: true }).setInputFiles(photo)
  await page.getByRole('button', { name: 'Send proof' }).click()
}

test('proof made without a connection is sent once it returns', async ({ page, context }) => {
  await signIn(page, 'member')
  // Visiting the site is enough: the open drives get saved in the background.
  await page.evaluate(() => navigator.serviceWorker.ready)
  await page.reload()
  await expect
    .poll(() => page.evaluate(async () => !!(await caches.match('/api/drives/1')) && !!(await caches.match('/'))))
    .toBe(true)

  await context.setOffline(true)
  await page.goto('/g/kelab-alam-hijau')
  await expect(page.getByText('No connection.')).toBeVisible()
  await page.getByRole('link', { name: 'Mangrove planting, Kuala Selangor' }).first().click()
  await expect(page.getByRole('heading', { level: 1, name: 'Mangrove planting' })).toBeVisible()
  await page.getByRole('link', { name: 'Send proof' }).click()
  await page.getByLabel('Before photo (optional)').setInputFiles('server/demo/river-before.jpg')
  await fill(page, '7', 'server/demo/oil.jpg')
  await expect(page.getByRole('heading', { name: '1 proof is still on this device' })).toBeVisible()

  // It survives closing the page.
  await page.close()
  const later = await context.newPage()
  await later.goto('/')
  await expect(later.getByText('7 trees')).toBeVisible()
  await context.setOffline(false)
  await expect(later.getByRole('link', { name: '7 trees' })).toBeVisible()
  await expect(later.getByRole('heading', { name: 'still on this device' })).toBeHidden()
  await later.getByRole('link', { name: '7 trees' }).click()
  await expect(later.getByAltText('The place before the work')).toBeVisible()
})

test('an answer that gets lost does not send the proof twice', async ({ page }) => {
  await signIn(page, 'member')
  await page.goto('/d/1/send')
  let first = true
  await page.route('**/api/drives/1/proofs', async (r) => {
    if (!first) return r.continue()
    first = false
    await r.fetch()
    await r.abort()
  })
  await fill(page, '3', 'server/demo/jars.jpg')
  await expect(page.getByRole('link', { name: '3 trees' })).toHaveCount(1)
  await expect(page.getByRole('heading', { name: 'still on this device' })).toBeHidden()
})

test('proof the server refuses stays, with the reason', async ({ page }) => {
  await signIn(page, 'member')
  await page.goto('/d/1/send')
  // One handler throughout, so a retry can never slip past it to the real server.
  let reachable = false
  await page.route('**/api/drives/1/proofs', (r) =>
    reachable ? r.fulfill({ status: 404, json: { error: 'Drive not found.' } }) : r.abort(),
  )
  await fill(page, '5', 'server/demo/bags.jpg')
  await expect(page.getByRole('heading', { name: '1 proof is still on this device' })).toBeVisible()
  reachable = true
  await page.getByRole('button', { name: 'Try now' }).click()
  await expect(page.getByText('Drive not found.')).toBeVisible()
  page.once('dialog', (d) => d.accept())
  await page.getByRole('button', { name: 'Delete' }).click()
  await expect(page.getByRole('heading', { name: 'still on this device' })).toBeHidden()
})

test('the page kept for offline use is not one proof in particular', async ({ page, request }) => {
  await signIn(page, 'member')
  await page.evaluate(() => navigator.serviceWorker.ready)
  await page.reload()
  const wall = (await (await request.get('/api/groups/kelab-alam-hijau')).json()).wall
  await page.goto(`/p/${wall[0].code}`)
  await page.goto('/d/1')
  await page.waitForLoadState('networkidle')
  const kept = await page.evaluate(async () => (await (await caches.match('/'))!.text()))
  expect(kept).toContain('id="root"')
  expect(kept).not.toContain('og:title')
})
