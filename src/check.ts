import type { Anchor, Entry, Proof, RecordCopy } from './api'

/** Hashing in the browser only works on https (or localhost). */
export const canCheck = () => !!globalThis.crypto?.subtle

const hex = (b: ArrayBuffer) => [...new Uint8Array(b)].map((x) => x.toString(16).padStart(2, '0')).join('')
export const sha256 = async (data: string | ArrayBuffer) =>
  hex(await crypto.subtle.digest('SHA-256', typeof data === 'string' ? new TextEncoder().encode(data) : data))

export type Facts = {
  seq: number
  kind: 'approve' | 'revoke'
  ref: string
  at: string
  group?: string
  drive?: string
  amount?: number
  unit?: string
  done_on?: string
  photo?: string
  copy?: string
  person?: string
}
export const facts = (e: Entry) => JSON.parse(e.body) as Facts

/** Recomputes every hash here in the browser. Returns what is wrong, or null. */
export async function checkRecord({ entries, anchors }: RecordCopy): Promise<string | null> {
  let prev = '0'.repeat(64)
  for (const [i, e] of entries.entries()) {
    if (e.seq !== i + 1 || facts(e).seq !== i + 1) return `Entry ${i + 1} is missing or out of order.`
    if (e.prev !== prev || (await sha256(`${prev}\n${e.body}`)) !== e.hash) return `Entry ${i + 1} has been changed.`
    prev = e.hash
  }
  const off = anchors.find((a: Anchor) => entries[a.seq - 1]?.hash !== a.hash)
  return off ? `Entry ${off.seq} does not match its timestamp.` : null
}

export type Line = { ok: boolean; text: string }

/** Compares a proof's page with what the record says about it. */
export async function checkProof(p: Proof, copy: RecordCopy, photo: ArrayBuffer | null) {
  const broken = await checkRecord(copy)
  const about = copy.entries.map(facts).filter((f) => f.ref === p.ref)
  const f = about.find((x) => x.kind === 'approve')
  const lines: Line[] = [
    broken
      ? { ok: false, text: broken }
      : { ok: true, text: `All ${copy.entries.length} entries in the public record are intact.` },
  ]
  if (!f) return { lines: [...lines, { ok: false, text: 'This proof is not in the public record.' }], entry: null }
  const same = f.amount === p.amount && f.unit === p.unit && f.done_on === p.done_on
  lines.push({
    ok: same,
    text: same ? 'The amount and date match the record.' : 'The amount or date is different from the record.',
  })
  if (p.name && p.salt) {
    const ok = (await sha256(`${p.salt}:${p.name}`)) === f.person
    lines.push({ ok, text: ok ? 'The name matches the record.' : 'The name is different from the record.' })
  }
  if (photo) {
    const ok = (await sha256(photo)) === f.copy
    lines.push({ ok, text: ok ? 'The photo matches the record.' : 'The photo is different from the record.' })
  }
  if (about.some((x) => x.kind === 'revoke')) lines.push({ ok: false, text: 'The record says this approval was withdrawn.' })
  return { lines, entry: f }
}
