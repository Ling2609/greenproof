import { createContext, useContext } from 'react'
import type { Me } from './api'

/** undefined while loading, null when signed out. */
export const MeContext = createContext<{ me: Me | null | undefined; refresh: () => Promise<void> }>({
  me: undefined,
  refresh: async () => {},
})
export const useMe = () => useContext(MeContext)

const TEAM = 'greenproof-team'
/** Someone opened a team link before they were in the group. */
export const rememberTeam = (path: string) => localStorage.setItem(TEAM, `${Date.now()} ${path}`)
/** Where to take them once they've joined. Works once, within a day. */
export function teamToReturnTo(): string | null {
  const [at, path] = (localStorage.getItem(TEAM) ?? '').split(' ')
  localStorage.removeItem(TEAM)
  return Date.now() - Number(at) < 86_400_000 && /^\/p\/\w+\/team$/.test(path) ? path : null
}
