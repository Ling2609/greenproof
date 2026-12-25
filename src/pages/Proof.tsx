import { useEffect, useState } from 'react'
import { Link, useNavigate, useParams } from 'react-router-dom'
import { api, day, message, num, photo, spaced, useLoad, type Proof, type RecordPart } from '../api'
import { canCheck, checkProof, sha256, type Facts, type Line } from '../check'
import { Area, Changed, Confirm, Failed, Flag, Form, Qr, Tag, Title, Wait } from '../ui'

export default function ProofPage() {
  const { code = '' } = useParams()
  const { data: p, error, again } = useLoad<Proof>(`/proofs/${encodeURIComponent(code)}`)
  if (error)
    return <Failed error={error} again={again} missing="If someone just sent you this link, their proof is probably still waiting to be checked. Try again in a day or two. Otherwise the link may be mistyped, or its owner may have removed it." />
  if (!p) return <Wait />
  return <Shown key={p.code + p.status + p.has_photo} p={p} again={again} />
}

function Shown({ p, again }: { p: Proof; again: () => Promise<void> }) {
  const listed = p.status === 'approved' || p.status === 'revoked'
  const what = `${num(p.amount)} ${p.unit}`
  const { result, problem } = useCheck(p, listed)
  return (
    <div className="page space-y-8">
      <Title>{`${what}${p.name ? ` by ${p.name}` : ''}`}</Title>
      {p.status === 'pending' && p.yours && (
        <div className="rounded-lg bg-tag px-5 pt-4 pb-3" role="status">
          <h2>Sent. Now an organiser checks it.</h2>
          <p>Only you and the organisers of {p.group.name} can see this page until then, so wait before sharing the link.</p>
        </div>
      )}
      {p.status === 'pending' && !p.yours && <p className="rounded-lg bg-tag px-5 pt-4 pb-3">This is waiting to be checked. <Link className="link" to="/review">Go to Review</Link></p>}
      {p.status === 'approved' && p.claimed !== null && (
        <p className="no-print rounded-lg bg-tag-2 px-5 pt-4 pb-3">
          {p.yours ? <Changed claimed={p.claimed} amount={p.amount} note={p.review_note} /> : <>The member sent {num(p.claimed)}. It was changed to {num(p.amount)}: “{p.review_note}”</>}
          <span className="block text-sm">Only you and this group's organisers can see this note.</span>
        </p>
      )}
      {p.status === 'rejected' && (
        <div className="rounded-lg bg-stop-bg px-5 pt-4 pb-3 text-stop">
          <h2>Not approved</h2>
          <p>“{p.review_note}”</p>
          {p.yours && <Link className="link" to={`/d/${p.drive.id}/send`}>Send a new photo</Link>}
        </div>
      )}
      {p.status === 'revoked' && (
        <div className="rounded-lg bg-stop-bg px-5 pt-4 pb-3 text-stop">
          <h2>This approval was withdrawn</h2>
          <p>It no longer counts. The organiser's reason: “{p.review_note}”</p>
        </div>
      )}

      <article className="overflow-hidden rounded-lg bg-white md:grid md:grid-cols-[1.25fr_1fr] print:grid print:grid-cols-2 print:border-2 print:border-line">
        {p.has_photo ? (
          <div className="flex flex-col bg-ink">
            {p.before_copy && (
              <div className="relative grow">
                <img src={photo(p.code, 'before')} alt="The place before the work" className="h-full max-h-[36rem] w-full object-contain print:max-h-72" />
                <Tag>Before</Tag>
              </div>
            )}
            <div className="relative grow">
              <img src={photo(p.code, 'full')} alt={`Photo sent as proof of ${what}`} className={`h-full max-h-[36rem] w-full object-contain ${p.before_copy ? 'print:max-h-72' : ''}`} />
              {p.before_copy && <Tag>After</Tag>}
            </div>
          </div>
        ) : (
          <div className="grid min-h-56 place-items-center bg-mist p-6 text-center text-soft">The person who sent this deleted their photo and name.</div>
        )}
        <div className="flex flex-col gap-5 py-6 pr-6 sm:py-8">
          <h1 className={p.status === 'approved' ? '' : 'opacity-60'}><Flag big>{what}</Flag></h1>
          <div className="space-y-5 pl-6">
            <div>
              {p.name && <p className="text-2xl leading-tight font-extrabold">{p.name}</p>}
              <p>{day(p.done_on)}</p>
            </div>
            <div>
              <p><Link className="link" to={`/d/${p.drive.id}`}>{result?.entry?.drive ?? p.drive.title}</Link></p>
              <p>{result?.entry?.group ?? p.group.name}</p>
            </div>
            {p.note && <p className="whitespace-pre-line">“{p.note}”</p>}
            {listed && (
              <div className="flex items-center gap-4 border-t-2 border-mist pt-5">
                <Qr text={`${location.origin}/p/${p.code}`} />
                <div>
                  <p className="text-lg font-extrabold">{spaced(p.code)}</p>
                  {p.status === 'approved' && <p className="text-sm">Checked and approved by an organiser on {day(p.reviewed_at!)}. Scan to verify.</p>}
                </div>
              </div>
            )}
          </div>
        </div>
      </article>

      {listed && <Checks p={p} result={result} problem={problem} />}
      <Actions p={p} again={again} listed={listed} />
    </div>
  )
}

type Result = { lines: Line[]; entry: Facts | null }

function useCheck(p: Proof, listed: boolean) {
  const [result, setResult] = useState<Result>()
  const [problem, setProblem] = useState('')
  useEffect(() => {
    if (!listed || !canCheck()) return
    let on = true
    const pic = (size: 'full' | 'before', there: boolean) =>
      there ? fetch(photo(p.code, size)).then((r) => (r.ok ? r.arrayBuffer() : null)) : null
    Promise.all([api<RecordPart>(`/proofs/${p.code}/record`), pic('full', p.has_photo), pic('before', p.has_photo && !!p.before_copy)])
      .then(([part, bytes, before]) => checkProof(p, part, bytes, before))
      .then((r) => on && setResult(r), (e) => on && setProblem(message(e)))
    return () => {
      on = false
    }
  }, [p, listed])
  return { result, problem }
}

const Mark = ({ ok }: { ok: boolean }) => (
  <svg viewBox="0 0 24 24" className={`mt-0.5 size-5 shrink-0 ${ok ? 'text-leaf-2' : 'text-stop'}`} role="img" aria-label={ok ? 'Yes' : 'Problem'}>
    <path d={ok ? 'M4 13l5 5L20 6' : 'M5 5l14 14M19 5L5 19'} stroke="currentColor" strokeWidth="4" fill="none" />
  </svg>
)

function Checks({ p, result, problem }: { p: Proof; result?: Result; problem: string }) {
  const [own, setOwn] = useState<Line>()
  async function compare(f?: File) {
    if (!f) return
    const h = await sha256(await f.arrayBuffer())
    if (h === p.photo_sha) setOwn({ ok: true, text: 'This is the original photo that was sent.' })
    else if (h === p.before_sha) setOwn({ ok: true, text: 'This is the original before photo that was sent.' })
    else if (h === p.copy_sha || h === p.before_copy) setOwn({ ok: true, text: 'This is the copy of the photo shown on this page.' })
    else setOwn({ ok: false, text: 'This file is not the one that was sent. Editing, screenshots, chat apps and iPhone format conversion all change a file, so try the untouched original.' })
  }
  if (!canCheck()) return <p className="no-print">To check this proof against the public record, open this page over https.</p>
  const good = result?.lines.every((l) => l.ok)
  return (
    <section className="grid gap-8 md:grid-cols-2">
      <div aria-live="polite">
        <h2>{problem ? "The check didn't finish" : !result ? 'Checking…' : good ? 'This proof checks out' : 'This proof does not check out'}</h2>
        {problem && <p className="mt-2">{problem}</p>}
        <ul className="mt-3 space-y-2">
          {result?.lines.map((l) => <li key={l.text} className="flex gap-3"><Mark ok={l.ok} />{l.text}</li>)}
        </ul>
        <p className="no-print mt-3 text-sm text-soft">Your browser just worked this out for itself. <Link className="link" to="/record">Check the whole record</Link></p>
      </div>
      <div className="no-print">
        <h2>Have the original photo?</h2>
        <p className="mt-2">Choose it to see if it's the exact file that was sent. It stays on your device.</p>
        <input type="file" accept="image/*" aria-label="Original photo" className="mt-3 block w-full file:mr-3 file:min-h-11 file:cursor-pointer file:rounded-md file:border-0 file:bg-leaf file:px-4 file:pt-0.5 file:font-bold file:text-white" onChange={(e) => compare(e.target.files?.[0])} />
        <div role="status">{own && <p className="mt-3 flex gap-3"><Mark ok={own.ok} />{own.text}</p>}</div>
      </div>
    </section>
  )
}

function Actions({ p, again, listed }: { p: Proof; again: () => Promise<void>; listed: boolean }) {
  const go = useNavigate()
  const [revoking, setRevoking] = useState(false)
  const [copied, setCopied] = useState(false)
  const canRevoke = p.organiser && p.status === 'approved'
  return (
    <section className="no-print flex flex-wrap items-start gap-3 border-t-2 border-line pt-6 empty:hidden">
      {p.status === 'approved' && (
        <>
          <button className="btn" onClick={() => navigator.clipboard?.writeText(`${location.origin}/p/${p.code}`).then(() => setCopied(true))}>{copied ? 'Copied' : 'Copy link'}</button>
          <button className="btn-quiet" onClick={() => print()}>Print certificate</button>
        </>
      )}
      {p.yours && p.has_photo && (
        <>
          {p.status !== 'rejected' && p.status !== 'revoked' && (
            <Confirm
              label={p.is_public ? 'Hide from group page' : 'Show on group page'}
              question={p.is_public ? "Your photo and name will leave the group's public page. This page keeps working for people with the link." : `Your photo and name will show on ${p.group.name}'s public page${p.status === 'pending' ? " once it's approved" : ''}.`}
              yes={p.is_public ? 'Hide it' : 'Show it'}
              run={async () => {
                await api(`/proofs/${p.code}`, 'PATCH', { is_public: !p.is_public })
                await again()
              }}
            />
          )}
          <Confirm
            look="btn-stop"
            label={listed ? 'Delete my photo and name' : 'Delete this proof'}
            question={listed ? "The amount keeps counting for the group, but this page will no longer show that it was you. This can't be undone." : "The photo and everything you wrote will be deleted. This can't be undone."}
            yes="Delete"
            run={async () => {
              await api(`/proofs/${p.code}`, 'DELETE')
              if (listed) await again()
              else go('/')
            }}
          />
        </>
      )}
      {canRevoke && !revoking && <button className="btn-stop" onClick={() => setRevoking(true)}>Withdraw approval…</button>}
      {canRevoke && revoking && (
        <div className="sheet w-full">
          <Form look="btn-stop" button="Withdraw approval" onSend={async (f) => {
            await api(`/proofs/${p.code}/revoke`, 'POST', { note: f.get('note') })
            await again()
          }} extra={<button type="button" className="btn-quiet" onClick={() => setRevoking(false)}>Cancel</button>}>
            <Area label="Why are you withdrawing it?" name="note" required minLength={3} maxLength={300} autoFocus hint="This is shown on the proof's page. The amount leaves the total, and the record keeps both the approval and the withdrawal." />
          </Form>
        </div>
      )}
    </section>
  )
}
