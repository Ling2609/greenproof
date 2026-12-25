import { useCallback, useEffect, useState } from 'react'

export class ApiError extends Error {
  status: number
  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

export async function api<T = unknown>(path: string, method = 'GET', body?: unknown, seconds?: number): Promise<T> {
  let res: Response
  try {
    res = await fetch('/api' + path, {
      method,
      headers: body === undefined || body instanceof FormData ? undefined : { 'content-type': 'application/json' },
      signal: seconds ? AbortSignal.timeout(seconds * 1000) : undefined,
      body: body === undefined ? undefined : body instanceof FormData ? body : JSON.stringify(body),
    })
  } catch {
    throw new ApiError(0, "Can't reach GreenProof. Check your connection and try again.")
  }
  const data = await res.json().catch(() => null)
  if (!res.ok) throw new ApiError(res.status, data?.error ?? 'GreenProof is not responding properly. Try again in a minute.')
  return data as T
}

/** The server never got it, so it's safe and worthwhile to try again later. */
export const unreachable = (e: unknown) => e instanceof ApiError && (e.status === 0 || e.status >= 502)

export const message = (e: unknown) => (e instanceof Error ? e.message : String(e))

/** Loads something when the page opens, and again when `again` is called. */
export function useLoad<T>(path: string) {
  const [state, set] = useState<{ path: string; data?: T; error?: ApiError }>({ path })
  const again = useCallback(
    () =>
      api<T>(path).then(
        (data) => set({ path, data }),
        (error) => set({ path, error }),
      ),
    [path],
  )
  useEffect(() => {
    let on = true
    const show = (data: T) => on && set({ path, data })
    api<T>(path).then(show, (error) => on && set({ path, error }))
    // Someone else may have changed it while this tab was in the background.
    const back = () => api<T>(path).then(show, () => {})
    addEventListener('focus', back)
    return () => {
      on = false
      removeEventListener('focus', back)
    }
  }, [path])
  return state.path === path ? { ...state, again } : { path, again, data: undefined, error: undefined }
}

export type Role = 'organiser' | 'member' | null
export type Me = {
  name: string
  email: string
  notify: boolean
  groups: { slug: string; name: string; role: Role; waiting: number }[]
}
export type Drive = {
  id: number
  title: string
  about: string
  unit: string
  goal: number | null
  starts_on: string
  ends_on: string
  total: number
  proofs: number
  people: number
}
export type WallItem = { code: string; name: string | null; amount: number; unit: string; done_on: string; drive: string; others: number }
export type Member = { id: number; name: string; email: string; role: Role; you: boolean }
export type Group = {
  slug: string
  name: string
  about: string
  role: Role
  drives: Drive[]
  wall: WallItem[]
  join_code?: string
  members?: Member[]
}
export type DrivePage = Drive & { group: { slug: string; name: string }; role: Role; wall: WallItem[]; join_code?: string; by_person?: { name: string | null; email: string | null; amount: number; proofs: number }[]; can_delete?: boolean; checked?: Checked[] }
export type Checked = { code: string; name: string | null; amount: number; status: Status; done_on: string; others: number }
export type Status = 'pending' | 'approved' | 'rejected' | 'revoked'
export type MyProof = {
  code: string
  status: Status
  amount: number
  unit: string
  done_on: string
  drive: string
  drive_id: number
  group: string
  review_note: string
  /** What the member sent, if the organiser approved a different amount. */
  claimed: number | null
  has_photo: boolean
  /** Your own name as it is on this proof. */
  name: string | null
  /** False if someone else sent it and you were part of the team. */
  sender: boolean
  sent_by: string | null
  people: number
  /** The proof that was sent in place of this rejected one. */
  next: string | null
}
export type LookAt =
  | { kind: 'date'; taken_on: string }
  | { kind: 'unchanged' }
  | { kind: 'same' | 'alike'; code: string; name: string | null; drive: string }
export type Waiting = {
  code: string
  name: string | null
  amount: number
  unit: string
  note: string
  done_on: string
  taken_on: string | null
  drive: string
  drive_id: number
  group: string
  has_before: boolean
  yours: boolean
  team: { id: number; name: string | null; email: string | null }[]
  look_at: LookAt[]
}
export type Proof = {
  code: string
  status: Status
  name: string | null
  salt: string | null
  amount: number
  unit: string
  note: string
  done_on: string
  has_photo: boolean
  photo_sha: string
  copy_sha: string
  /** Only if they also sent a photo from before the work. */
  before_sha: string | null
  before_copy: string | null
  review_note: string
  /** What the member sent, if the organiser approved a different amount. */
  claimed: number | null
  sent_at: string
  reviewed_at: string | null
  drive: { id: number; title: string }
  group: { slug: string; name: string }
  is_public: boolean
  /** The proof that was sent in place of this rejected one. */
  next: string | null
  yours: boolean
  organiser: boolean
  /** People besides the sender. One who took their name off has none. */
  team: { id: number; name: string | null; salt: string | null; email: string | null; you: boolean }[]
  ref: string
}
export type Entry = { seq: number; prev: string; body: string; hash: string }
export type Anchor = { seq: number; hash: string; network: string; digest: string; at: string }
/** The part of the record around one proof. `about` holds every entry on that proof. */
export type RecordPart = { about: Entry[]; entries: Entry[]; total: number }
export type Site = { mail: boolean; invite_only: boolean }
export type RecordCopy = { entries: Entry[]; anchors: Anchor[] }

const dates = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'long', year: 'numeric' })
/** Takes a plain date, or a UTC time which is shown in the reader's own day. */
export const day = (s: string) => dates.format(s.length === 10 ? new Date(s + 'T12:00') : new Date(s))
export const num = (n: number) => n.toLocaleString('en-GB', { maximumFractionDigits: 2 })
export const today = (plus = 0) => {
  const d = new Date()
  d.setDate(d.getDate() + plus)
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
}
export const span = (from: string, to: string) => (from === to ? day(from) : `${day(from)} to ${day(to)}`)
export const others = (n: number) => (n === 1 ? '1 other' : `${n} others`)
export const list = (names: string[]) => new Intl.ListFormat('en-GB').format(names)
export const spaced = (code: string) => code.replace(/(.{4})(?=.)/g, '$1-')
export const photo = (code: string, size: 'full' | 'thumb' | 'before') => `/api/proofs/${code}/photo/${size}`
