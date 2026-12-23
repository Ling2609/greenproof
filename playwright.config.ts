import { defineConfig, devices } from '@playwright/test'

/** Runs against the real server, on a fresh sample database each time. */
const PORT = 3055
export default defineConfig({
  testDir: 'tests',
  workers: 1,
  forbidOnly: !!process.env.CI,
  use: {
    actionTimeout: 6000,
    baseURL: `http://localhost:${PORT}`,
    trace: 'retain-on-failure',
    launchOptions: { executablePath: process.env.CHROME_BIN || undefined },
  },
  projects: [{ name: 'chromium', use: devices['Desktop Chrome'] }],
  webServer: {
    command:
      'node -e "fs.rmSync(\'test-results/data\',{recursive:true,force:true});fs.mkdirSync(\'test-results/data\',{recursive:true})" && ./server/target/debug/greenproof demo && ./server/target/debug/greenproof',
    url: `http://localhost:${PORT}/healthz`,
    env: { DATA_DIR: 'test-results/data', ADDR: `127.0.0.1:${PORT}`, PUBLIC_URL: `http://localhost:${PORT}` },
  },
})
