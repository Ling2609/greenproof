import type { Page } from '@playwright/test'

export const PASSWORD = 'greenproof-demo'

export async function signIn(page: Page, who: 'organiser' | 'member') {
  await page.goto('/signin')
  await page.getByLabel('Email').fill(`${who}@example.com`)
  await page.getByLabel('Password').fill(PASSWORD)
  await page.getByRole('button', { name: 'Sign in' }).click()
  await page.getByRole('heading', { name: 'My proof' }).waitFor()
}
