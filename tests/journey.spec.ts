import { expect, test } from '@playwright/test'
import { readFileSync } from 'node:fs'
import { PASSWORD, signIn } from './helpers'

const PHOTO = 'server/demo/seedlings.jpg'

test('a new group, from its first drive to a verified certificate', async ({ browser }) => {
  const organiser = await (await browser.newContext()).newPage()
  const member = await (await browser.newContext()).newPage()
  const visitor = await (await browser.newContext()).newPage()

  // The organiser signs up, starts a group and a drive.
  await organiser.goto('/')
  await organiser.getByRole('link', { name: 'Create an account' }).click()
  await organiser.getByLabel('Name').fill('Aisyah')
  await organiser.getByLabel('Email').fill('aisyah@example.com')
  await organiser.getByLabel('Password').fill('a long password')
  await organiser.getByRole('button', { name: 'Create account' }).click()
  await organiser.getByRole('link', { name: 'Start a group' }).click()
  await organiser.getByLabel('Group name').fill('Taman Kita')
  await organiser.getByRole('button', { name: 'Start group' }).click()
  await organiser.getByRole('link', { name: 'Start a drive' }).click()
  await organiser.getByLabel('Name').fill('Herb garden')
  await organiser.getByLabel("What you're counting").fill('plants')
  await organiser.getByLabel('Goal (optional)').fill('50')
  await organiser.getByRole('button', { name: 'Start drive' }).click()
  await expect(organiser.getByRole('heading', { name: 'Herb garden' })).toBeVisible()
  await organiser.getByRole('link', { name: 'Taman Kita' }).click()
  const invite = await organiser.getByLabel('Invite link').inputValue()

  // A member follows the invite, which survives creating an account.
  await member.goto(invite)
  await member.getByRole('link', { name: 'Create an account to join' }).click()
  await member.getByLabel('Name').fill('Jun Hao')
  await member.getByLabel('Email').fill('junhao@example.com')
  await member.getByLabel('Password').fill('another long one')
  await member.getByRole('button', { name: 'Create account' }).click()
  await member.getByRole('button', { name: 'Join' }).click()
  await member.getByRole('link', { name: 'Send proof' }).click()

  // Forgetting the photo is explained, and nothing typed is lost.
  await member.getByLabel('How many plants?').fill('12')
  await member.getByRole('button', { name: 'Send proof' }).click()
  await expect(member.getByRole('alert')).toHaveText('Add a photo first.')
  await expect(member.getByLabel('How many plants?')).toHaveValue('12')
  await member.getByLabel('Photo', { exact: true }).setInputFiles(PHOTO)
  await expect(member.getByAltText('The photo you chose')).toBeVisible()
  await expect(member.getByRole('alert')).toBeHidden()
  await member.getByRole('button', { name: 'Send proof' }).click()
  await expect(member.getByRole('heading', { name: 'Sent. Now an organiser checks it.' })).toBeVisible()
  const link = member.url()

  await visitor.goto(link)
  await expect(visitor.getByRole('heading', { name: "This page doesn't exist" })).toBeVisible()
  await expect(visitor.getByText('probably still waiting to be checked')).toBeVisible()

  // The organiser corrects the amount and approves.
  await organiser.getByRole('link', { name: 'My proof' }).click()
  await organiser.getByRole('link', { name: 'Review 1 waiting' }).click()
  await organiser.getByLabel('Amount (plants)').fill('10')
  await organiser.getByLabel('Why did you change it?').fill('I count 10 pots')
  await organiser.getByRole('button', { name: 'Approve' }).click()
  await expect(organiser.getByRole('heading', { name: 'Nothing to review' })).toBeVisible()
  await expect(organiser.getByRole('link', { name: 'Review', exact: true })).toBeVisible()

  // The member is told about the change, and nobody else is.
  const change = 'You sent 12. The organiser changed it to 10: “I count 10 pots”'
  await member.goto('/')
  await expect(member.getByText(change)).toBeVisible()
  await member.goto(link)
  await expect(member.getByText(change)).toBeVisible()

  // Anyone with the link can now verify it, including against the original file.
  await visitor.goto(link)
  await expect(visitor.getByRole('heading', { name: '10 plants' })).toBeVisible()
  await expect(visitor.getByText('I count 10 pots')).toBeHidden()
  await expect(visitor.getByRole('heading', { name: 'This proof checks out' })).toBeVisible()
  await expect(visitor.getByText('The photo matches the record.')).toBeVisible()
  await visitor.getByLabel('Original photo').setInputFiles(PHOTO)
  await expect(visitor.getByText('This is the original photo that was sent.')).toBeVisible()
  await visitor.getByLabel('Original photo').setInputFiles('server/demo/river.jpg')
  await expect(visitor.getByText('This file is not the one that was sent.')).toBeVisible()

  // Withdrawing the approval shows on the same page.
  await organiser.goto(link)
  await organiser.getByRole('button', { name: 'Withdraw approval…' }).click()
  await organiser.getByLabel('Why are you withdrawing it?').fill('Counted twice')
  await organiser.getByRole('button', { name: 'Withdraw approval' }).click()
  await expect(organiser.getByRole('heading', { name: 'This approval was withdrawn' })).toBeVisible()
  await visitor.reload()
  await expect(visitor.getByRole('heading', { name: 'The record shows the withdrawal' })).toBeVisible()
})

test('rejecting asks for a reason and tells the member', async ({ page }) => {
  await signIn(page, 'organiser')
  await page.goto('/review')
  await expect(page.getByText("Exactly the same photo as Tan Wei Jie's proof")).toBeVisible()
  const card = page.getByRole('listitem').filter({ has: page.getByRole('heading', { name: 'Tan Wei Jie' }) })
  await card.getByRole('button', { name: 'Reject…' }).click()
  await card.getByLabel('What should Tan Wei Jie fix?').fill('Show every bag')
  await card.getByRole('button', { name: 'Reject', exact: true }).click()
  await expect(page.getByRole('heading', { name: '1 proof to review' })).toBeVisible()
  await page.getByRole('link', { name: 'Account' }).click()
  await page.getByRole('button', { name: 'Sign out' }).click()
  await expect(page.getByRole('link', { name: 'Create an account' })).toBeVisible()
  await signIn(page, 'member')
  await expect(page.getByText('“Show every bag”')).toBeVisible()
})

test('a certificate code can be typed in from paper', async ({ page, request }) => {
  const drive = await (await request.get('/api/drives/1')).json()
  const code: string = drive.wall[0].code
  await page.goto('/')
  await page.getByLabel('Proof code').fill(code.toLowerCase().replace(/(.{4})/g, '$1 '))
  await page.getByRole('button', { name: 'Check' }).click()
  await expect(page.getByRole('heading', { name: 'This proof checks out' })).toBeVisible()
})

test('a changed record or page is caught in the browser', async ({ page, request }) => {
  const record = await (await request.get('/api/record')).json()
  const drive = await (await request.get('/api/drives/1')).json()

  record.entries[1].body = record.entries[1].body.replace('31', '310')
  await page.route('**/api/record', (r) => r.fulfill({ json: record }))
  await page.goto('/record')
  await expect(page.getByRole('heading', { name: 'The record has been tampered with' })).toBeVisible()
  await expect(page.getByText('Entry 2 has been changed.')).toBeVisible()
  await page.unroute('**/api/record')

  const path = `/api/proofs/${drive.wall[0].code}`
  const proof = await (await request.get(path)).json()
  await page.route('**' + path, (r) => r.fulfill({ json: { ...proof, name: 'Someone Else', amount: 4000 } }))
  await page.goto(`/p/${proof.code}`)
  await expect(page.getByText('The amount or date is different from the record.')).toBeVisible()
  await expect(page.getByText('The name is different from the record.')).toBeVisible()
  await page.unroute('**' + path)

  // Leaving something out does not get past the check either.
  await page.route('**' + path, (r) => r.fulfill({ json: { ...proof, name: 'Someone Else', salt: null } }))
  await page.route('**/photo/full', (r) => r.fulfill({ status: 404 }))
  await page.reload()
  await expect(page.getByText('The name is different from the record.')).toBeVisible()
  await expect(page.getByText('The photo is missing.')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'This proof does not check out' })).toBeVisible()
})

test('a timestamp on Sui is shown, and one that does not match is caught', async ({ page, request }) => {
  const record = await (await request.get('/api/record')).json()
  const { seq, hash } = record.entries[2]
  const anchor = { seq, hash, network: 'testnet', digest: 'abc', at: '2026-01-02T03:04:05Z' }
  await page.route('**/api/record', (r) => r.fulfill({ json: { ...record, anchors: [anchor] } }))
  await page.goto('/record')
  await expect(page.getByRole('link', { name: 'Open the transaction' })).toHaveAttribute('href', /testnet\/tx\/abc/)
  await expect(page.getByRole('heading', { name: 'intact' })).toBeVisible()
  await page.unroute('**/api/record')
  await page.route('**/api/record', (r) =>
    r.fulfill({ json: { ...record, anchors: [{ ...anchor, hash: 'f'.repeat(64) }] } }),
  )
  await page.reload()
  await expect(page.getByText(`Entry ${seq} does not match its timestamp.`)).toBeVisible()
})

test('typed text is never run as code', async ({ page }) => {
  let ran = false
  page.on('dialog', (d) => {
    ran = true
    return d.dismiss()
  })
  await signIn(page, 'organiser')
  await page.goto('/groups/new')
  const name = '<img src=x onerror=alert(1)>'
  await page.getByLabel('Group name').fill(name)
  await page.getByRole('button', { name: 'Start group' }).click()
  await expect(page.getByRole('heading', { name })).toBeVisible()
  expect(ran).toBe(false)
  for (const next of ['//evil.example', '/%09/evil.example', '/%5Cevil.example', 'javascript:alert(1)']) {
    await page.goto('/signin?next=' + next)
    await expect(page).toHaveURL(/localhost:\d+\/$/)
  }
})

test('the spreadsheet downloads with everything in it', async ({ page }) => {
  await signIn(page, 'organiser')
  await page.goto('/g/kelab-alam-hijau')
  const [file] = await Promise.all([
    page.waitForEvent('download'),
    page.getByRole('link', { name: 'Download spreadsheet' }).click(),
  ])
  const csv = readFileSync(await file.path(), 'utf8')
  expect(file.suggestedFilename()).toBe('kelab-alam-hijau-proofs.csv')
  expect(csv.trim().split('\r\n')).toHaveLength(9)
})

test('an organiser deletes a drive, then the group', async ({ page }) => {
  await signIn(page, 'organiser')
  await page.goto('/groups/new')
  await page.getByLabel('Group name').fill('Short Lived')
  await page.getByRole('button', { name: 'Start group' }).click()
  await page.getByRole('link', { name: 'Start a drive' }).click()
  await page.getByLabel('Name').fill('A mistake')
  await page.getByLabel("What you're counting").fill('trees')
  await page.getByRole('button', { name: 'Start drive' }).click()
  await page.getByRole('link', { name: 'Edit drive' }).click()
  await page.getByRole('button', { name: 'Delete drive' }).click()
  await page.getByRole('button', { name: 'Delete drive' }).click()
  await expect(page.getByRole('heading', { name: 'Short Lived' })).toBeVisible()
  await expect(page.getByText('A mistake')).toBeHidden()
  await page.getByText('Delete this group').first().click()
  await page.getByLabel('Type Short Lived to confirm').fill('Short Lived')
  await page.getByRole('button', { name: 'Delete this group' }).click()
  await expect(page.getByRole('heading', { name: 'My proof' })).toBeVisible()
  await expect(page.getByRole('link', { name: 'Short Lived' })).toBeHidden()
})

test('scanning a poster leads a newcomer to the form for that drive', async ({ page, browser }) => {
  await signIn(page, 'organiser')
  await page.goto('/d/1')
  await page.getByRole('link', { name: 'Make a poster' }).click()
  await expect(page.getByRole('img', { name: 'QR code to join' })).toBeVisible()
  const { join_code } = await (await page.request.get('/api/drives/1')).json()

  const phone = await (await browser.newContext()).newPage()
  expect((await (await phone.request.get('/api/drives/1')).json()).join_code).toBeUndefined()
  await phone.goto(`/join/${join_code}?d=1`)
  await phone.getByRole('link', { name: 'Create an account to join' }).click()
  await phone.getByLabel('Name').fill('Mei')
  await phone.getByLabel('Email').fill('mei@example.com')
  await phone.getByLabel('Password').fill('yet another long one')
  await phone.getByRole('button', { name: 'Create account' }).click()
  await phone.getByRole('button', { name: 'Join' }).click()
  await expect(phone.getByLabel('How many trees?')).toBeVisible()
})

test('proof cannot be sent before a drive starts', async ({ page }) => {
  await signIn(page, 'organiser')
  const made = await page.request.post('/api/groups/kelab-alam-hijau/drives', {
    data: { title: 'Next year', about: '', unit: 'trees', goal: null, starts_on: '2999-01-01', ends_on: '2999-01-02' },
  })
  await page.goto(`/d/${(await made.json()).id}/send`)
  await expect(page.getByRole('heading', { name: "This drive hasn't started" })).toBeVisible()
})

test('a summary adds up approved proof and leaves out the rest', async ({ page }) => {
  await signIn(page, 'member')
  await page.getByRole('link', { name: 'Print a summary' }).click()
  await expect(page.getByText('1 approved proof')).toBeVisible()
  await expect(page.getByText('24 trees').first()).toBeVisible()
  await expect(page.getByText('kg of litter')).toBeHidden()
  await page.getByLabel('To').fill('2020-01-01')
  await expect(page.getByText('No approved proof between these dates.')).toBeVisible()
})

test('approving at the bottom of a phone screen shows that it worked', async ({ browser }) => {
  const page = await (await browser.newContext({ viewport: { width: 390, height: 700 } })).newPage()
  await signIn(page, 'member')
  // Extra bytes make each photo new to the server, so other tests can still send the originals.
  for (const n of ['a', 'b', 'c']) {
    const sent = await page.request.post('/api/drives/1/proofs', {
      multipart: {
        amount: '2',
        done_on: new Date().toISOString().slice(0, 10),
        note: '',
        photo: { name: 'x.jpg', mimeType: 'image/jpeg', buffer: Buffer.concat([readFileSync(PHOTO), Buffer.from(n)]) },
      },
    })
    expect(sent.ok()).toBe(true)
  }
  await page.request.post('/api/signout', { data: {} })
  await signIn(page, 'organiser')
  await page.goto('/review')
  await page.getByRole('button', { name: 'Approve' }).last().click()
  await expect(page.getByText("Approved Tan Wei Jie's proof.")).toBeInViewport()
})

test('before and after photos are both checked against the record', async ({ page }) => {
  await signIn(page, 'organiser')
  await page.goto('/d/2')
  await page.getByRole('link', { name: /Hafiz Osman/ }).click()
  await expect(page.getByAltText('The place before the work')).toBeVisible()
  await expect(page.getByText('The before photo matches the record.')).toBeVisible()
  await page.getByLabel('Original photo').setInputFiles('server/demo/river-before.jpg')
  await expect(page.getByText('This is the original before photo that was sent.')).toBeVisible()

  await page.route('**/photo/before', (r) => r.fulfill({ path: 'server/demo/river.jpg' }))
  await page.reload()
  await expect(page.getByText('The before photo is different from the record.')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'This proof does not check out' })).toBeVisible()
})

test('organisers get a list of who did how much, which prints only if they ask', async ({ page }) => {
  await signIn(page, 'organiser')
  await page.goto('/d/3')
  const row = page.getByRole('row', { name: 'Hafiz Osman 31 litres of oil 1 proof' })
  await expect(row).toBeVisible()
  await page.emulateMedia({ media: 'print' })
  await expect(row).toBeHidden()
  await page.emulateMedia({ media: 'screen' })
  await page.getByLabel('Include it in the printed report').check()
  await page.emulateMedia({ media: 'print' })
  await expect(row).toBeVisible()
})

test('a finished drive can be run again', async ({ page }) => {
  await signIn(page, 'organiser')
  await page.goto('/d/3')
  await page.getByRole('link', { name: 'Run it again' }).click()
  await expect(page.getByLabel("What you're counting")).toHaveValue('litres of oil')
  const days = async (label: string) => Date.parse(await page.getByLabel(label).inputValue()) / 86_400_000
  expect((await days('Last day')) - (await days('First day'))).toBe(50)
  await page.getByLabel('Name').fill('Oil collection, round two')
  await page.getByRole('button', { name: 'Start drive' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Oil collection, round two' })).toBeVisible()
  await expect(page.getByText('No approved proof yet')).toBeVisible()
})

test('a long review list can be narrowed to one drive', async ({ page }) => {
  const w = (n: number, drive_id: number, drive: string) => ({
    code: `CODE${n}`, name: `Person ${n}`, amount: n, unit: 'trees', note: '', done_on: '2026-01-05', taken_on: null,
    drive, drive_id, group: 'G', has_before: false, yours: false, team: [], look_at: [],
  })
  await page.route('**/api/review', (r) => r.fulfill({ json: [w(1, 1, 'Trees'), w(2, 2, 'River'), w(3, 1, 'Trees')] }))
  await signIn(page, 'organiser')
  await page.goto('/review')
  await page.getByLabel('Drive').selectOption('Trees (2)')
  await expect(page.getByRole('heading', { level: 2 })).toHaveText(['Person 1', 'Person 3'])
  await page.getByLabel('Drive').selectOption('All drives (3)')
  await expect(page.getByRole('heading', { level: 2 })).toHaveCount(3)
})

test('people who worked together share one proof', async ({ page, browser, request }) => {
  await signIn(page, 'member')
  await page.goto('/d/2/send')
  await page.getByLabel('How many kg of litter?').fill('9')
  await page.getByLabel('Photo', { exact: true }).setInputFiles({
    name: 'x.jpg', mimeType: 'image/jpeg', buffer: Buffer.concat([readFileSync(PHOTO), Buffer.from('team')]),
  })
  await page.getByRole('button', { name: 'Send proof' }).click()
  const link = await page.getByLabel('Link for your team').inputValue()
  const proof = page.url()

  // A teammate signs in from the link and adds their own name.
  const priya = await (await browser.newContext()).newPage()
  await priya.goto(link)
  await priya.getByLabel('Email').fill('priya@example.com')
  await priya.getByLabel('Password').fill(PASSWORD)
  await priya.getByRole('button', { name: 'Sign in' }).click()
  await priya.getByRole('button', { name: 'I was there, add my name' }).click()
  await expect(priya.getByRole('heading', { name: 'Your name is on it. Now an organiser checks it.' })).toBeVisible()
  await priya.goto('/')
  await expect(priya.getByText('Sent by Tan Wei Jie')).toBeVisible()

  // The organiser rejects it once. Sending it again keeps what was typed, and the team.
  const organiser = await (await browser.newContext()).newPage()
  await signIn(organiser, 'organiser')
  await organiser.goto('/review')
  const card = organiser.getByRole('listitem').filter({ hasText: 'with Priya Nair' })
  await card.getByRole('button', { name: 'Reject…' }).click()
  await card.getByLabel('What should Tan Wei Jie fix?').fill('Too dark')
  await card.getByRole('button', { name: 'Reject' }).click()
  await page.goto(proof)
  await page.getByRole('link', { name: 'Send it again' }).click()
  await expect(page.getByText('The organiser wrote: “Too dark”')).toBeVisible()
  await expect(page.getByLabel('How many kg of litter?')).toHaveValue('9')
  await page.getByLabel('Photo', { exact: true }).setInputFiles({
    name: 'x.jpg', mimeType: 'image/jpeg', buffer: Buffer.concat([readFileSync(PHOTO), Buffer.from('brighter')]),
  })
  await page.getByRole('button', { name: 'Send proof' }).click()
  await expect(page.getByRole('button', { name: 'Take Priya Nair off' })).toBeVisible()
  await organiser.reload()
  await card.getByRole('button', { name: 'Approve' }).click()
  await expect(organiser.getByText("Approved Tan Wei Jie's proof.")).toBeVisible()

  // The approved page names both, and the record agrees.
  await page.reload()
  await expect(page.getByText('with Priya Nair')).toBeVisible()
  await expect(page.getByText('The team matches the record.')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'This proof checks out' })).toBeVisible()

  // A chat app reads the title and photo straight from the page.
  const html = await (await request.get(page.url())).text()
  expect(html).toContain('content="9 kg of litter by Tan Wei Jie and 1 other"')
  const photo = /og:image" content="([^"]+)"/.exec(html)![1]
  expect((await request.get(photo)).headers()['content-type']).toBe('image/jpeg')

  await page.route('**/api/proofs/*', async (r) => {
    const res = await r.fetch()
    const p = await res.json()
    p.team[0].name = 'Someone Else'
    await r.fulfill({ json: p })
  })
  await page.reload()
  await expect(page.getByText('The team is different from the record.')).toBeVisible()
})

test('approving waits if someone joined the proof in the meantime', async ({ page }) => {
  await signIn(page, 'organiser')
  let asked: unknown
  await page.route('**/approve', (r) => {
    asked = r.request().postDataJSON()
    return r.fulfill({ status: 409, json: { error: 'The people on this proof changed while you were looking.' } })
  })
  await page.route('**/api/review', (r) =>
    r.fulfill({
      json: [{
        code: 'CODE1', name: 'Ali', amount: 2, unit: 'trees', note: '', done_on: '2026-01-05', taken_on: null,
        drive: 'D', drive_id: 1, group: 'G', has_before: false, yours: false, look_at: [],
        team: [{ id: 7, name: 'Ali', email: 'ali2@example.com' }, { id: 9, name: 'Mei', email: 'mei@example.com' }],
      }],
    }),
  )
  await page.goto('/review')
  await expect(page.getByText('with Ali (ali2@example.com) and Mei')).toBeVisible()
  await page.getByRole('button', { name: 'Approve' }).click()
  await expect(page.getByText('The people on this proof changed')).toBeInViewport()
  expect(asked).toMatchObject({ team: [7, 9] })
})

test('organisers find any proof they checked, and can type a code when signed in', async ({ page }) => {
  await signIn(page, 'organiser')
  await expect(page.getByLabel('Proof code')).toBeVisible()
  await page.goto('/d/3')
  await page.getByText("Every proof you've checked").click()
  await page.getByRole('link', { name: /Hafiz Osman.*31 litres of oil.*Approved/ }).click()
  await expect(page.getByRole('button', { name: 'Withdraw approval…' })).toBeVisible()
})

test('scrolling over a number does not change it', async ({ page }) => {
  await signIn(page, 'member')
  await page.goto('/d/1/send')
  const box = page.getByLabel('How many trees?')
  await box.fill('24')
  await box.hover()
  await page.mouse.wheel(0, 300)
  await expect(box).toHaveValue('24')
  await expect(box).not.toBeFocused()
})

test('a photo that cannot be sent is refused when it is chosen', async ({ page }) => {
  await signIn(page, 'member')
  await page.goto('/d/1/send')
  const choose = (name: string, buffer: Buffer) =>
    page.getByLabel('Photo', { exact: true }).setInputFiles({ name, mimeType: 'image/jpeg', buffer })
  await choose('big.jpg', Buffer.alloc(21 << 20))
  await expect(page.getByRole('alert')).toHaveText('big.jpg is over 20 MB. Choose a smaller photo.')
  await choose('odd.heic', Buffer.from('not a photo'))
  await expect(page.getByRole('alert')).toContainText("This browser can't open odd.heic.")
  await page.getByLabel('How many trees?').fill('1')
  await page.getByRole('button', { name: 'Send proof' }).click()
  await expect(page.getByLabel('Photo', { exact: true })).toBeFocused()
})

for (const [size, title, about] of [
  ['A4', 'Trees', ''],
  ['Letter', 'Mangrove planting at Kuala Selangor', 'Weigh the bag first, and keep the scale in view. '.repeat(4)],
  ['A4', 'Mangrove planting at Kuala Selangor '.repeat(3).slice(0, 100), 'Keep the scale in view.\n'.repeat(12)],
  ['Letter', 'W'.repeat(100), 'Weigh the bag first, and keep the scale in view. '.repeat(20)],
] as const)
  test(`a poster with ${title.length + about.length} letters fits one ${size} page`, async ({ browser }) => {
    // The service worker would fetch the real drive past the changed one below.
    const page = await (await browser.newContext({ serviceWorkers: 'block' })).newPage()
    await signIn(page, 'organiser')
    await page.route('**/api/drives/1', async (r) => {
      const d = await (await r.fetch()).json()
      await r.fulfill({ json: { ...d, title, about } })
    })
    await page.goto('/d/1/poster')
    await expect(page.getByRole('img', { name: 'QR code to join' })).toBeVisible()
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(title)
    const margin = '1.27cm'
    const pdf = await page.pdf({ format: size, printBackground: true, margin: { top: margin, bottom: margin, left: margin, right: margin }, path: `test-results/poster-${title.length + about.length}.pdf` })
    expect(pdf.toString('latin1').match(/\/Type\s*\/Page\b/g)).toHaveLength(1)
  })

test('a team link opened too early works after joining the group', async ({ page, browser }) => {
  await signIn(page, 'organiser')
  const { slug } = await (await page.request.post('/api/groups', { data: { name: 'River Friends', about: '' } })).json()
  const { id } = await (await page.request.post(`/api/groups/${slug}/drives`, {
    data: { title: 'Clean-up', about: '', unit: 'bags', goal: null, starts_on: '2026-01-01', ends_on: '2999-01-02' },
  })).json()
  const { code } = await (await page.request.post(`/api/drives/${id}/proofs`, {
    multipart: { amount: '2', done_on: new Date().toISOString().slice(0, 10), note: '', photo: { name: 'x.jpg', mimeType: 'image/jpeg', buffer: readFileSync(PHOTO) } },
  })).json()
  const { join_code } = await (await page.request.get(`/api/groups/${slug}`)).json()

  const friend = await (await browser.newContext()).newPage()
  await signIn(friend, 'member')
  await friend.goto(`/p/${code}/team`)
  await expect(friend.getByRole('heading', { name: "You're not in this group yet" })).toBeVisible()
  await friend.goto(`/join/${join_code}`)
  await friend.getByRole('button', { name: 'Join' }).click()
  await friend.getByRole('button', { name: 'I was there, add my name' }).click()
  await expect(friend.getByRole('heading', { name: 'Your name is on it.' })).toBeVisible()
})
