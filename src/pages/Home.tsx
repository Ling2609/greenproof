import { Link, useLocation } from 'react-router-dom'
import { day, num, others, useLoad, type MyProof } from '../api'
import { useMe } from '../me'
import { Outbox, StillHere } from '../Offline'
import { Changed, CodeBox, Failed, Said, Thumb, Title, Wait } from '../ui'

export default function Home() {
  const { me } = useMe()
  if (me === undefined) return <Wait />
  return me ? <Mine /> : <Welcome />
}

const steps = [
  ['Do the work', 'Plant, clean up or recycle with your group.'],
  ['Photograph it', 'Send the photo and the amount from your phone.'],
  ['Get it checked', 'An organiser looks at it and approves it.'],
  ['Show anyone', 'Share a page that proves nothing was changed.'],
]

const Seedling = ({ className }: { className: string }) => (
  <svg viewBox="0 0 90 130" className={className} aria-hidden="true">
    <path d="M45 128V48M45 104 26 128M45 104l19 24M45 96 36 128M45 96l9 32" stroke="#3b3027" strokeWidth="4" fill="none" />
    <path d="M45 50C16 46 5 60 2 74c21 2 37-6 43-24ZM45 50c29-4 40 10 43 24-21 2-37-6-43-24ZM45 52C30 26 38 8 45 0c7 8 15 26 0 52Z" fill="#4f9467" />
  </svg>
)

function Welcome() {
  const said = useLocation().state?.said as string | undefined
  return (
    <>
      <Title>GreenProof</Title>
      <div className="mx-auto max-w-5xl space-y-3 px-4 py-4 empty:hidden sm:px-6"><StillHere />{said && <Said>{said}</Said>}</div>
      <section className="bg-leaf text-white">
        <div className="mx-auto max-w-5xl px-4 pt-10 pb-10 sm:px-6 sm:pt-16">
          <h1 className="max-w-3xl text-[clamp(2.4rem,1.5rem+4.4vw,4.4rem)]">You planted the trees. Now prove it.</h1>
          <p className="mt-5 max-w-xl text-lg">
            GreenProof is for clubs and communities that plant, clean up and recycle. Members send photos, organisers check
            them, and every approved one gets a page that anyone can verify.
          </p>
          <div className="mt-7 flex flex-wrap items-center gap-x-6 gap-y-3">
            <Link to="/signup" className="btn-tag">Create an account</Link>
            <p>Got an invite link from your group? Open that instead.</p>
          </div>
        </div>
        <div className="bg-mud">
          <ol className="mx-auto grid max-w-5xl gap-x-5 px-4 sm:px-6 md:grid-cols-4">
            {steps.map(([name, what], i) => (
              <li key={name} className="relative pt-5 last:pb-8 md:pt-0 md:pb-16 md:last:pb-16">
                <div className="stake relative bg-tag px-5 pt-5 pb-11 text-ink md:-mt-3 md:min-h-56">
                  <span className="block text-4xl font-extrabold">{i + 1}</span>
                  <h2 className="mt-1 text-xl">{name}</h2>
                  <p className="mt-1 pr-14 leading-snug md:pr-0">{what}</p>
                </div>
                <Seedling className="absolute right-3 bottom-0 h-24 md:-right-2 md:bottom-4 md:h-28" />
              </li>
            ))}
          </ol>
        </div>
      </section>
      <section className="page grid gap-10 md:grid-cols-2">
        <div>
          <h2>Check a proof</h2>
          <p className="mt-2">Type the 12-character code from a printed certificate, or scan its QR code.</p>
          <CodeBox />
        </div>
        <div>
          <h2>Why people can trust it</h2>
          <p className="mt-2">
            Nobody can approve their own proof. Each approval goes into a public record where every entry seals the one before
            it, so changing an old one breaks all that follow. <Link className="link" to="/record">See the record</Link>
          </p>
        </div>
      </section>
    </>
  )
}

const says = {
  pending: 'Waiting for an organiser',
  approved: 'Approved',
  rejected: 'Not approved',
  revoked: 'Approval withdrawn',
}

function Mine() {
  const { me } = useMe()
  const { data, error, again } = useLoad<MyProof[]>('/my/proofs')
  if (error)
    return (
      <>
        <div className="page-narrow pb-0"><Outbox sent={again} /></div>
        {error.status === 0 ? (
          <div className="page-narrow space-y-4">
            <Title>My proof</Title>
            <h1>My proof</h1>
            <p>There's no connection, so your list can't be shown yet. You can still send proof from a drive you've opened before.</p>
            <button className="btn-quiet" onClick={again}>Try again</button>
          </div>
        ) : (
          <Failed error={error} again={again} />
        )}
      </>
    )
  if (!data || !me) return <Wait />
  return (
    <div className="page grid gap-10 md:grid-cols-[1fr_17rem]">
      <Title>My proof</Title>
      <section>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h1>My proof</h1>
          {data.some((p) => p.status === 'approved') && <Link className="btn-quiet" to="/summary">Print a summary</Link>}
        </div>
        <Outbox sent={again} />
        {data.length === 0 ? (
          <div className="sheet mt-6">
            <h2>Nothing sent yet</h2>
            <p className="mt-2">
              {me.groups.length
                ? 'Open one of your groups, pick a drive, and send a photo of what you did.'
                : 'First join a group: open the invite link an organiser gave you. If you run a group, start it here.'}
            </p>
            {me.groups.length === 0 && <Link to="/groups/new" className="btn mt-4">Start a group</Link>}
          </div>
        ) : (
          <ul className="mt-6 space-y-3">
            {data.map((p) => (
              <li key={p.code} className="relative flex gap-4 rounded-lg bg-white p-3">
                {p.has_photo ? (
                  <Thumb code={p.code} className="size-24 shrink-0" />
                ) : (
                  <span className="grid size-24 shrink-0 place-items-center rounded-md bg-mist text-center text-sm text-soft">Photo deleted</span>
                )}
                <div className="min-w-0 pt-1">
                  <Link to={`/p/${p.code}`} className="link text-lg after:absolute after:inset-0">{num(p.amount)} {p.unit}</Link>
                  <p className="leading-snug">{p.drive}, {day(p.done_on)}</p>
                  {!p.sender && <p className="leading-snug">{p.sent_by ? `Sent by ${p.sent_by}` : 'Sent by someone on your team'}</p>}
                  {p.sender && p.people > 1 && <p className="leading-snug">With {others(p.people - 1)}</p>}
                  <p className={`mt-1 font-bold ${p.status === 'approved' ? 'text-leaf-2' : p.status === 'pending' ? 'text-soft' : 'text-stop'}`}>{says[p.status]}</p>
                  {p.status === 'approved' ? (
                    p.claimed !== null && <p className="leading-snug"><Changed claimed={p.claimed} amount={p.amount} note={p.review_note} /></p>
                  ) : (
                    p.review_note && <p className="leading-snug">“{p.review_note}”</p>
                  )}
                  {p.status === 'rejected' && p.sender && (p.next
                    ? <Link className="link relative z-1 inline-flex min-h-11 items-center" to={`/p/${p.next}`}>Sent again. See the new one</Link>
                    : <Link className="link relative z-1 inline-flex min-h-11 items-center" to={`/d/${p.drive_id}/send?again=${p.code}`}>Send it again</Link>)}
                  {p.status === 'rejected' && !p.sender && <p className="text-sm">{p.sent_by ?? 'Whoever sent it'} can send it again, and you stay on it.</p>}
                </div>
              </li>
            ))}
          </ul>
        )}
      </section>
      <section>
        <h2 className="md:pt-3">My groups</h2>
        <ul className="mt-3 divide-y-2 divide-line border-y-2 border-line empty:hidden">
          {me.groups.map((g) => (
            <li key={g.slug}>
              <Link to={`/g/${g.slug}`} className="block py-3 font-bold hover:underline">
                {g.name}
                {g.role === 'organiser' && <span className="block text-sm font-normal text-soft">You organise this</span>}
              </Link>
            </li>
          ))}
        </ul>
        {(me.groups.length > 0 || data.length > 0) && <Link to="/groups/new" className="link mt-2 inline-flex min-h-11 items-center">Start another group</Link>}
        <h2 className="mt-8">Check a proof</h2>
        <p className="mt-2">Type the code from a certificate or a summary.</p>
        <CodeBox />
      </section>
    </div>
  )
}
