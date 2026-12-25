import type { Anchor, Entry, Proof, RecordCopy, RecordPart } from './api'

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
  before?: string
  before_copy?: string
  person?: string
  team?: string[]
}
export const facts = (e: Entry) => JSON.parse(e.body) as Facts

/** Recomputes the hashes of entries in a row. Returns what is wrong, or null. */
async function checkRow(entries: Entry[], first: number, prev: string): Promise<string | null> {
  for (const [i, e] of entries.entries()) {
    const seq = first + i
    if (e.seq !== seq || facts(e).seq !== seq) return `Entry ${seq} is missing or out of order.`
    if (e.prev !== prev || (await sha256(`${prev}\n${e.body}`)) !== e.hash) return `Entry ${seq} has been changed.`
    prev = e.hash
  }
  return null
}

/** Recomputes the whole record here in the browser. */
export async function checkRecord({ entries, anchors }: RecordCopy): Promise<string | null> {
  const wrong = await checkRow(entries, 1, '0'.repeat(64))
  if (wrong) return wrong
  const off = anchors.find((a: Anchor) => entries[a.seq - 1]?.hash !== a.hash)
  return off ? `Entry ${off.seq} does not match its timestamp.` : null
}

export type Line = { ok: boolean; text: string; withdrawn?: true }

/** Compares a proof's page with what the record says about it. */
export async function checkProof(p: Proof, part: RecordPart, photo: ArrayBuffer | null, before: ArrayBuffer | null) {
  const about = part.about.map(facts).filter((f) => f.ref === p.ref)
  const f = about.find((x) => x.kind === 'approve')
  if (!f) return { lines: [{ ok: false, text: 'This proof is not in the public record.' }], entry: null }
  const own = part.entries.find((e) => e.seq === f.seq)
  const after = part.entries.length - 1
  const broken =
    own?.body === part.about.find((e) => e.seq === f.seq)?.body
      ? await checkRow(part.entries, f.seq, part.entries[0]?.prev)
      : `Entry ${f.seq} has been changed.`
  const lines: Line[] = [
    broken
      ? { ok: false, text: broken }
      : {
          ok: true,
          text: `Entry ${f.seq} in the public record is intact${after > 0 ? `, and so ${after === 1 ? 'is the one' : `are the ${after}`} after it` : ''}.`,
        },
  ]
  const same = f.amount === p.amount && f.unit === p.unit && f.done_on === p.done_on
  lines.push({
    ok: same,
    text: same ? 'The amount and date match the record.' : 'The amount or date is different from the record.',
  })
  if (p.name) {
    const ok = !!p.salt && (await sha256(`${p.salt}:${p.name}`)) === f.person
    lines.push({ ok, text: ok ? 'The name matches the record.' : 'The name is different from the record.' })
  }
  const team = f.team ?? []
  if (team.length || p.team.length) {
    let ok = team.length === p.team.length
    for (const [i, t] of p.team.entries()) if (t.name && (await sha256(`${t.salt}:${t.name}`)) !== team[i]) ok = false
    lines.push({ ok, text: ok ? 'The team matches the record.' : 'The team is different from the record.' })
  }
  if (p.has_photo) {
    const ok = !!photo && (await sha256(photo)) === f.copy
    lines.push({ ok, text: ok ? 'The photo matches the record.' : photo ? 'The photo is different from the record.' : 'The photo is missing.' })
  }
  if (p.has_photo && (f.before_copy || p.before_copy)) {
    const ok = !!before && (await sha256(before)) === f.before_copy
    lines.push({ ok, text: ok ? 'The before photo matches the record.' : before ? 'The before photo is different from the record.' : 'The before photo is missing.' })
  }
  if (about.some((x) => x.kind === 'revoke')) lines.push({ ok: false, text: 'The record says this approval was withdrawn.', withdrawn: true })
  return { lines, entry: f }
}
