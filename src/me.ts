import { createContext, useContext } from 'react'
import type { Me } from './api'

/** undefined while loading, null when signed out. */
export const MeContext = createContext<{ me: Me | null | undefined; refresh: () => Promise<void> }>({
  me: undefined,
  refresh: async () => {},
})
export const useMe = () => useContext(MeContext)
