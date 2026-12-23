import { useCallback, useEffect, useState, useSyncExternalStore } from 'react'
import { api, day, num, type Drive, type Group } from './api'
import { useMe } from './me'
import { drop, kept, onChange, sendKept, type Kept } from './outbox'

const watch = (f: () => void) => {
  addEventListener('online', f)
  addEventListener('offline', f)
  return () => {
    removeEventListener('online', f)
    removeEventListener('offline', f)
  }
}

/** Says when there is no connection, and gets drives ready for the next time there isn't. */
export function Offline() {
  const online = useSyncExternalStore(watch, () => navigator.onLine)
  const { me } = useMe()
  const slugs = me?.groups.map((g) => g.slug).join()
  useEffect(() => {
    if (!slugs || !navigator.serviceWorker?.controller) return
    const get = <T,>(path: string) => api<T>(path).catch(() => null)
    const ready = async () => {
      const today = new Date().toISOString().slice(0, 10)
      for (const s of slugs.split(',').slice(0, 5)) {
        const g = await get<Group>(`/groups/${s}`)
        for (const d of g?.drives.filter((d: Drive) => d.ends_on >= today).slice(0, 5) ?? []) await get(`/drives/${d.id}`)
      }
    }
    const t = setTimeout(ready, 1500)
    return () => clearTimeout(t)
  }, [slugs])
  if (online) return null
  return (
    <p role="status" className="no-print bg-tag px-4 pt-2.5 pb-1.5 text-center font-bold">
      No connection. You can still send proof: it waits on this device until you're back online.
    </p>
  )
}

export function Outbox({ sent }: { sent: () => void }) {
  const { me } = useMe()
  const [list, setList] = useState<Kept[]>([])
  const email = me?.email ?? ''
  const refresh = useCallback(() => kept(email).then(setList), [email])
  const send = useCallback(
    async (again?: number) => {
      if (await sendKept(email, again)) sent()
    },
    [email, sent],
  )
  useEffect(() => {
    refresh()
    send()
    const off = onChange(refresh)
    const t = setInterval(send, 30_000)
    const now = () => send()
    addEventListener('online', now)
    return () => {
      off()
      clearInterval(t)
      removeEventListener('online', now)
    }
  }, [refresh, send])
  if (!list.length) return null
  return (
    <section className="mt-6 rounded-lg bg-tag-2 p-5">
      <h2>{list.length === 1 ? '1 proof is' : `${list.length} proofs are`} still on this device</h2>
      <p className="mt-1">{list.some((k) => !k.error) ? "It sends by itself when there's a connection and this page is open. Don't clear your browser data before then." : 'It could not be sent.'}</p>
      <ul className="mt-3 divide-y-2 divide-tag">
        {list.map((k) => {
          const f = Object.fromEntries(k.fields)
          return (
            <li key={k.id} className="flex flex-wrap items-center gap-x-4 gap-y-1 py-3">
              <div className="mr-auto min-w-0">
                <p className="font-bold">{num(Number(f.amount))} {k.unit}</p>
                <p className="leading-snug">{k.title}, {day(f.done_on)}</p>
                {k.error && <p className="font-bold text-stop">{k.error}</p>}
              </div>
              <button className="link min-h-11" onClick={() => send(k.id)}>Try now</button>
              <button className="link min-h-11" onClick={() => confirm('Delete this proof? It has not been sent.') && drop(k.id)}>Delete</button>
            </li>
          )
        })}
      </ul>
    </section>
  )
}
