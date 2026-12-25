import { useState } from 'react'
import { Link } from 'react-router-dom'
import { api, day, list, others, photo, useLoad, type LookAt, type Waiting } from '../api'
import { useMe } from '../me'
import { Area, Failed, Form, Input, Said, Tag, Title, Wait } from '../ui'

export default function Review() {
  const { refresh } = useMe()
  const { data, error, again } = useLoad<Waiting[]>('/review')
  const [said, setSaid] = useState('')
  const [only, setOnly] = useState(0)
  if (error) return <Failed error={error} again={again} />
  if (!data) return <Wait />
  const list = data.filter((w) => !w.yours)
  const own = data.length - list.length
  const drives = new Map(list.map((w) => [w.drive_id, w.drive]))
  const shown = drives.has(only) ? list.filter((w) => w.drive_id === only) : list
  const done = async (words: string) => {
    setSaid(words)
    await Promise.all([again(), refresh()])
  }
  return (
    <div className="page space-y-6">
      <Title>Review</Title>
      <h1>{list.length === 0 ? 'Nothing to review' : list.length === 1 ? '1 proof to review' : `${list.length} proofs to review`}</h1>
      <Said>{said}</Said>
      {list.length === 0 && <p>New proof shows up here as soon as someone sends it.</p>}
      {own > 0 && <p>{own === 1 ? 'One proof with your own name on it is' : `${own} proofs with your own name on them are`} waiting for another organiser.</p>}
      {drives.size > 1 && (
        <label className="block max-w-md font-bold">
          Drive
          <select className="field mt-1 font-normal" value={drives.has(only) ? only : 0} onChange={(e) => setOnly(Number(e.target.value))}>
            <option value={0}>All drives ({list.length})</option>
            {[...drives].map(([id, title]) => <option key={id} value={id}>{title} ({list.filter((w) => w.drive_id === id).length})</option>)}
          </select>
        </label>
      )}
      <ul className="space-y-6">
        {shown.map((w) => <Card key={w.code} w={w} done={done} />)}
      </ul>
    </div>
  )
}

function Card({ w, done }: { w: Waiting; done: (s: string) => Promise<void> }) {
  const [rejecting, setRejecting] = useState(false)
  const [amount, setAmount] = useState(String(w.amount))
  const changed = amount !== '' && Number(amount) !== w.amount
  return (
    <li className="grid overflow-hidden rounded-lg bg-white md:grid-cols-[1.15fr_1fr]">
      <div className="flex flex-col bg-ink">
        {w.has_before && <Pic w={w} size="before" label="Before" />}
        <Pic w={w} size="full" label={w.has_before ? 'After' : ''} />
      </div>
      <div className="space-y-4 p-5 sm:p-7">
        <div>
          <h2>{w.name}</h2>
          {w.team.length > 0 && <p className="leading-snug font-bold">with {list(w.team.map((n) => n ?? others(1)))}. <Link className="link font-normal" to={`/p/${w.code}`}>Someone wasn't there?</Link></p>}
          <p>{w.drive}, on {day(w.done_on)}</p>
          {w.note && <p className="mt-2 whitespace-pre-line">“{w.note}”</p>}
        </div>
        {w.look_at.length > 0 ? (
          <div className="rounded-md bg-tag-2 px-4 pt-3 pb-2.5">
            <p className="font-extrabold">Look closer before approving</p>
            <ul className="mt-1 space-y-1">{w.look_at.map((n, i) => <li key={i}><Note n={n} /></li>)}</ul>
          </div>
        ) : (
          <p className="text-sm text-soft">
            {w.taken_on ? 'The date stored in the photo fits.' : 'The photo has no date stored in it, which is normal for screenshots and photos sent through chat apps.'} It doesn't look like any other photo in this group.
          </p>
        )}
        {rejecting ? (
          <Form look="btn-stop" button="Reject" busy="Rejecting…" onSend={async (f) => {
            await api(`/proofs/${w.code}/reject`, 'POST', { note: f.get('note') })
            await done(`Rejected. ${w.name} can see your reason and try again.`)
          }} extra={<button type="button" className="btn-quiet" onClick={() => setRejecting(false)}>Back</button>}>
            <Area label={`What should ${w.name} fix?`} name="note" required minLength={3} maxLength={300} autoFocus />
          </Form>
        ) : (
          <Form look="btn-tag" button="Approve" busy="Approving…" onSend={async (f) => {
            await api(`/proofs/${w.code}/approve`, 'POST', { amount: Number(amount), note: f.get('why') ?? '' })
            await done(changed ? `Approved ${w.name}'s proof as ${amount} ${w.unit}. They can see why.` : `Approved ${w.name}'s proof.`)
          }} extra={<button type="button" className="btn-quiet" onClick={() => setRejecting(true)}>Reject…</button>}>
            <Input label={`Amount (${w.unit})`} name="amount" type="number" inputMode="decimal" min="0.01" step="0.01" max="1000000" required value={amount} onChange={(e) => setAmount(e.target.value)} hint="Correct it if the photo shows a different number." />
            {changed && <Input label="Why did you change it?" name="why" required minLength={3} maxLength={300} hint={`${w.name} sent ${w.amount} and will see this.`} />}
          </Form>
        )}
      </div>
    </li>
  )
}

/** Loads only once it's close to the screen, so a long list stays light on a phone. */
const Pic = ({ w, size, label }: { w: Waiting; size: 'full' | 'before'; label: string }) => (
  <div className="relative grow">
    <a href={photo(w.code, size)} target="_blank" rel="noreferrer" className="block h-full" aria-label={`Open ${w.name}'s ${size === 'before' ? 'before photo' : 'photo'} full size`}>
      <img src={photo(w.code, size)} loading="lazy" alt={size === 'before' ? `Before, sent by ${w.name}` : `Sent by ${w.name}`} className="h-full max-h-[34rem] min-h-60 w-full object-contain" />
    </a>
    {label && <Tag>{label}</Tag>}
  </div>
)

function Note({ n }: { n: LookAt }) {
  if (n.kind === 'date') return <>The camera says this was taken on {day(n.taken_on)}.</>
  if (n.kind === 'unchanged') return <>The before and after photos look almost the same.</>
  return (
    <>
      {n.kind === 'same' ? 'Exactly the same photo as ' : 'Looks a lot like '}
      <Link className="link" target="_blank" to={`/p/${n.code}`}>{n.name ?? 'another'}{n.name && "'s"} proof</Link> for {n.drive}.
    </>
  )
}
