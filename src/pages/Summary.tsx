import { useState } from 'react'
import { Link } from 'react-router-dom'
import { day, num, others, spaced, today, useLoad, type MyProof } from '../api'
import { useMe } from '../me'
import { Failed, Title, Wait } from '../ui'

/** Everything a person had approved, on paper, with codes that anyone can look up. */
export default function Summary() {
  const { me } = useMe()
  const { data, error, again } = useLoad<MyProof[]>('/my/proofs')
  const [from, setFrom] = useState('')
  const [to, setTo] = useState('')
  if (error) return <Failed error={error} again={again} />
  if (!data || !me) return <Wait />
  const list = data
    .filter((p) => p.status === 'approved' && p.has_photo && (!from || p.done_on >= from) && (!to || p.done_on <= to))
    .sort((a, b) => a.done_on.localeCompare(b.done_on))
  const totals = new Map<string, number>()
  for (const p of list) totals.set(p.unit, (totals.get(p.unit) ?? 0) + p.amount / p.people)
  return (
    <div className="page space-y-8">
      <Title>{`Summary for ${me.name}`}</Title>
      <div className="no-print flex flex-wrap items-end gap-4">
        <label className="font-bold">From<input type="date" className="field mt-1 font-normal" value={from} onChange={(e) => setFrom(e.target.value)} /></label>
        <label className="font-bold">To<input type="date" className="field mt-1 font-normal" value={to} onChange={(e) => setTo(e.target.value)} /></label>
        <button className="btn" disabled={!list.length} onClick={() => print()}>Print</button>
      </div>
      <header>
        <h1>{me.name}</h1>
        <p className="mt-2 text-lg">{list.length === 0 ? 'No approved proof between these dates.' : `${list.length} approved ${list.length === 1 ? 'proof' : 'proofs'}, ${day(list[0].done_on)}${list.length > 1 ? ` to ${day(list.at(-1)!.done_on)}` : ''}`}</p>
      </header>
      {list.length > 0 && (
        <>
          <ul className="flex flex-wrap gap-x-10 gap-y-3">
            {[...totals].map(([unit, n]) => <li key={unit}><strong className="text-3xl font-extrabold">{num(n)}</strong> {unit}</li>)}
          </ul>
          {list.some((p) => p.people > 1) && <p>Where people worked as a team, the total counts an equal share of the amount.</p>}
          <ul className="divide-y-2 divide-line border-y-2 border-line">
            {list.map((p) => (
              <li key={p.code} className="grid gap-x-6 py-3 break-inside-avoid sm:grid-cols-[9rem_1fr_auto] print:grid-cols-[9rem_1fr_auto]">
                <span>{day(p.done_on)}</span>
                <span>
                  <strong>{num(p.amount)} {p.unit}</strong>
                  <span className="block leading-snug">{p.drive}, {p.group}</span>
                  {p.people > 1 && <span className="block text-sm">Done together with {others(p.people - 1)}</span>}
                  {p.name !== me.name && <span className="block text-sm">Approved under the name {p.name}</span>}
                </span>
                <Link className="link self-start" to={`/p/${p.code}`}>{spaced(p.code)}</Link>
              </li>
            ))}
          </ul>
          <p className="max-w-2xl">To check any line, type its code at <strong>{location.host}</strong>. The page there shows the photo, the name and whether anything has changed. Printed on {day(today())}.</p>
        </>
      )}
    </div>
  )
}
