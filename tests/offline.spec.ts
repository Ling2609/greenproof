import { expect, test, type Page } from '@playwright/test'
import { readFileSync } from 'node:fs'
import { signIn } from './helpers'

/** Extra bytes make a photo new to the server, so other tests can still send the original. */
const fresh = (extra: string) => ({
  name: 'x.jpg', mimeType: 'image/jpeg', buffer: Buffer.concat([readFileSync('server/demo/bags.jpg'), Buffer.from(extra)]),
})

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

test('proof stuck on a weak signal can be left to send by itself', async ({ page }) => {
  await signIn(page, 'member')
  await page.goto('/d/1/send')
  await expect(page.getByLabel('How many trees?')).toBeVisible()
  await page.clock.install()
  let through = false
  await page.route('**/api/drives/1/proofs', (r) => (through ? r.continue() : undefined))
  await page.getByLabel('How many trees?').fill('11')
  await page.getByLabel('Photo', { exact: true }).setInputFiles(fresh('stuck'))
  await page.getByRole('button', { name: 'Send proof' }).click()
  await expect(page.getByRole('button', { name: 'Sending…' })).toBeVisible()
  await page.clock.runFor(13_000)
  await expect(page.getByText('This is taking a while.')).toBeVisible()
  through = true
  await page.getByRole('button', { name: 'Leave it to send by itself' }).click()
  await expect(page.getByRole('link', { name: '11 trees' })).toHaveCount(1)
  await expect(page.getByRole('heading', { name: 'still on this device' })).toBeHidden()
})

test('being signed out while sending loses nothing', async ({ page, context }) => {
  await signIn(page, 'member')
  await page.goto('/d/1/send')
  await expect(page.getByLabel('How many trees?')).toBeVisible()
  await context.clearCookies()
  await page.getByLabel('How many trees?').fill('13')
  await page.getByLabel('Photo', { exact: true }).setInputFiles(fresh('out'))
  await page.getByRole('button', { name: 'Send proof' }).click()
  await expect(page.getByText('1 proof is still waiting on this device.')).toBeVisible()
  await signIn(page, 'member')
  await expect(page.getByRole('link', { name: '13 trees' })).toHaveCount(1)
})

test('sending again without a connection still replaces the old proof', async ({ page, context }) => {
  await signIn(page, 'member')
  const { code } = await (await page.request.post('/api/drives/1/proofs', {
    multipart: { amount: '17', done_on: new Date().toISOString().slice(0, 10), note: '', photo: fresh('one') },
  })).json()
  await page.request.post('/api/signout', { data: {} })
  await signIn(page, 'organiser')
  await page.request.post(`/api/proofs/${code}/reject`, { data: { note: 'Too dark' } })
  await page.request.post('/api/signout', { data: {} })
  await signIn(page, 'member')
  await page.evaluate(() => navigator.serviceWorker.ready)
  await page.reload()
  await expect
    .poll(() => page.evaluate(async () => !!(await caches.match('/api/my/proofs')) && !!(await caches.match('/api/drives/1')) && !!(await caches.match('/'))))
    .toBe(true)
  await context.setOffline(true)
  await page.goto(`/d/1/send?again=${code}`)
  await expect(page.getByText('The organiser wrote: “Too dark”')).toBeVisible()
  await expect(page.getByLabel('How many trees?')).toHaveValue('17')
  await fill(page, '18', 'server/demo/river.jpg')
  await expect(page.getByRole('heading', { name: '1 proof is still on this device' })).toBeVisible()
  await context.setOffline(false)
  await expect(page.getByRole('link', { name: '18 trees' })).toBeVisible()
  const mine = await (await page.request.get('/api/my/proofs')).json()
  expect(mine.find((p: { code: string }) => p.code === code).next).toBe(mine[0].code)
  await expect(page.getByRole('link', { name: 'Sent again. See the new one' }).first()).toBeVisible()
})
