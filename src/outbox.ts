import { api, message, unreachable } from './api'

/** Proof that could not be sent yet. It waits in this browser's own storage. */
export type Kept = {
  id: number
  email: string
  drive: number
  title: string
  unit: string
  fields: [string, string][]
  photo: ArrayBuffer
  photoName: string
  photoType: string
  before?: { data: ArrayBuffer; name: string; type: string }
  /** Set when the server refused it, so trying again by itself won't help. */
  error?: string
}

const CHANGED = 'greenproof-outbox'
const tell = () => dispatchEvent(new Event(CHANGED))
export function onChange(f: () => void) {
  addEventListener(CHANGED, f)
  return () => removeEventListener(CHANGED, f)
}

function run<T>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  return new Promise((ok, no) => {
    const open = indexedDB.open('greenproof', 1)
    open.onupgradeneeded = () => open.result.createObjectStore('outbox', { keyPath: 'id', autoIncrement: true })
    open.onerror = () => no(open.error)
    open.onsuccess = () => {
      const tx = open.result.transaction('outbox', mode)
      const req = f(tx.objectStore('outbox'))
      // Only a finished transaction is really on disk.
      tx.oncomplete = () => {
        open.result.close()
        ok(req.result)
      }
      tx.onabort = tx.onerror = () => {
        open.result.close()
        no(tx.error)
      }
    }
  })
}

export async function keep(email: string, d: { id: number; title: string; unit: string }, body: FormData, photo: File, before: File | null) {
  const fields = [...body.entries()].filter((e): e is [string, string] => typeof e[1] === 'string')
  const item: Omit<Kept, 'id'> = {
    email,
    drive: d.id,
    title: d.title,
    unit: d.unit,
    fields,
    photo: await photo.arrayBuffer(),
    photoName: photo.name,
    photoType: photo.type,
    ...(before && { before: { data: await before.arrayBuffer(), name: before.name, type: before.type } }),
  }
  try {
    await run('readwrite', (s) => s.add(item))
  } catch {
    throw new Error("There's no connection, and this browser couldn't save your proof either. Keep the photo and try again later.")
  }
  navigator.storage?.persist?.()
  tell()
}

export const kept = async (email: string): Promise<Kept[]> =>
  (await run<Kept[]>('readonly', (s) => s.getAll()).catch(() => [])).filter((k) => k.email === email)

export async function drop(id: number) {
  await run('readwrite', (s) => s.delete(id))
  tell()
}

/** Sends what is waiting. Returns how many got through. */
export async function sendKept(email: string, again?: number): Promise<number> {
  const work = async () => {
    let sent = 0
    for (const k of await kept(email)) {
      if (k.error && k.id !== again) continue
      const body = new FormData()
      for (const [n, v] of k.fields) body.set(n, v)
      body.set('photo', new File([k.photo], k.photoName, { type: k.photoType }))
      if (k.before) body.set('before', new File([k.before.data], k.before.name, { type: k.before.type }))
      try {
        await api(`/drives/${k.drive}/proofs`, 'POST', body)
      } catch (e) {
        if (unreachable(e)) break
        const status = (e as { status?: number }).status
        // Signed out, or too many at once: leave the rest for later.
        if (status === 401 || status === 429) break
        // Already there: an earlier try got through but its answer got lost.
        if (status !== 409) {
          await run('readwrite', (s) => s.put({ ...k, error: message(e) }))
          tell()
          continue
        }
      }
      await drop(k.id)
      sent++
    }
    return sent
  }
  // One tab at a time, so nothing is sent twice.
  return navigator.locks ? navigator.locks.request('greenproof-outbox', work) : work()
}

/** Forgets the pages saved for offline use. Waiting proof stays until its owner signs in again. */
export async function clearSaved() {
  await globalThis.caches?.delete('data')
}
