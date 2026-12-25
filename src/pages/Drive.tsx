import { useEffect, useId, useRef, useState, type DragEvent } from 'react'
import { Link, useNavigate, useParams, useSearchParams } from 'react-router-dom'
import { api, day, num, others, span, today, useLoad, type Checked, type Drive, type DrivePage as Page, type MyProof, type Proof, type Status } from '../api'
import { useMe } from '../me'
import { send } from '../outbox'
import { Area, Confirm, Failed, Form, Input, Problem, Progress, Qr, Title, Wait, Wall } from '../ui'

export function DrivePage() {
  const { id } = useParams()
  const { data: d, error, again } = useLoad<Page>(`/drives/${id}`)
  if (error) return <Failed error={error} again={again} />
  if (!d) return <Wait />
  const soon = d.starts_on > today()
  return (
    <div className="page space-y-10">
      <Title>{d.title}</Title>
      <header className="grid items-start gap-8 md:grid-cols-[1fr_20rem]">
        <div>
          <Link className="link" to={`/g/${d.group.slug}`}>{d.group.name}</Link>
          <h1 className="mt-2">{d.title}</h1>
          <p className="mt-2 text-soft">{span(d.starts_on, d.ends_on)}</p>
          {d.about && <p className="mt-4 max-w-xl text-lg whitespace-pre-line">{d.about}</p>}
          <div className="no-print mt-6 flex flex-wrap gap-3 empty:hidden">
            {d.role && !soon && <Link className="btn-tag" to={`/d/${id}/send`}>Send proof</Link>}
            {d.role === 'organiser' && (
              <>
                <Link className="btn-quiet" to={`/d/${id}/poster`}>Make a poster</Link>
                <button className="btn-quiet" onClick={() => print()}>Print report</button>
                <Link className="btn-quiet" to={`/d/${id}/edit`}>Edit drive</Link>
                <Link className="btn-quiet" to={`/g/${d.group.slug}/new-drive?like=${id}`}>Run it again</Link>
              </>
            )}
          </div>
          {!d.role && <p className="no-print mt-6">To take part, ask an organiser of {d.group.name} for an invite link.</p>}
          {d.role && soon && <p className="mt-6 font-bold">You can send proof from {day(d.starts_on)}.</p>}
        </div>
        <div className="sheet">
          <Progress total={d.total} goal={d.goal} unit={d.unit} />
          <p className="mt-3">{d.proofs === 0 ? 'No approved proof yet' : `From ${d.proofs} approved ${d.proofs === 1 ? 'proof' : 'proofs'} by ${d.people === 1 ? '1 person' : `${d.people} people`}`}</p>
          <p className="mt-3 hidden text-sm print:block">Printed on {day(today())}. Each proof was a photo checked by an organiser. See the current numbers at {location.host}/d/{d.id}</p>
        </div>
      </header>
      {!!d.by_person?.length && <People list={d.by_person} unit={d.unit} />}
      <section>
        <h2 className="mb-4">Approved photos</h2>
        {d.wall.length ? <Wall items={d.wall} /> : <p>None to show yet. Photos appear here once they're approved, if the person who took them agrees.</p>}
        {d.wall.length === 60 && <p className="mt-4">These are the latest 60.</p>}
      </section>
      {!!d.checked?.length && <AllChecked list={d.checked} unit={d.unit} />}
    </div>
  )
}

const WORDS: Record<Status, string> = { pending: 'Waiting', approved: 'Approved', rejected: 'Not approved', revoked: 'Withdrawn' }

/** The public photos leave some out, so this is how an organiser finds any proof again. */
function AllChecked({ list, unit }: { list: Checked[]; unit: string }) {
  return (
    <details className="sheet no-print">
      <summary className="cursor-pointer text-lg font-extrabold">Every proof you've checked ({list.length})</summary>
      <p className="mt-3">Only organisers see this list. Open one to print it or to withdraw its approval.</p>
      <ul className="mt-2 divide-y-2 divide-mist">
        {list.map((p) => (
          <li key={p.code}>
            <Link to={`/p/${p.code}`} className="flex min-h-11 flex-wrap items-center gap-x-4 py-2.5">
              <span className="link mr-auto min-w-0 font-bold">{p.name ?? 'Name taken off'}{p.others > 0 && ` and ${others(p.others)}`}</span>
              <span>{num(p.amount)} {unit}, {day(p.done_on)}</span>
              <span className={p.status === 'approved' ? 'text-soft' : 'font-bold text-stop'}>{WORDS[p.status]}</span>
            </Link>
          </li>
        ))}
      </ul>
    </details>
  )
}

/** Only organisers get this list, so it prints only if they ask for it. */
function People({ list, unit }: { list: NonNullable<Page['by_person']>; unit: string }) {
  const [printed, setPrinted] = useState(false)
  return (
    <section className={printed ? '' : 'no-print'}>
      <h2>Who did how much</h2>
      <div className="no-print mt-1 flex flex-wrap items-center justify-between gap-x-6">
        <p>Only organisers see this list. A team's amount is shared out equally.</p>
        <label className="flex min-h-11 items-center gap-3">
          <input type="checkbox" className="size-6 shrink-0 accent-leaf" checked={printed} onChange={(e) => setPrinted(e.target.checked)} />
          Include it in the printed report
        </label>
      </div>
      <table className="mt-3 w-full border-y-2 border-line text-left">
        <thead className="sr-only"><tr><th scope="col">Name</th><th scope="col">Amount</th><th scope="col">Approved proofs</th></tr></thead>
        <tbody className="divide-y-2 divide-line">
          {list.map((p, i) => (
            <tr key={i} className="break-inside-avoid">
              <th scope="row" className="py-2.5 pr-4">{p.name ?? <span className="font-normal">People who took their name off</span>}{p.name && p.email && list.filter((o) => o.name === p.name).length > 1 && <span className="block text-sm font-normal break-all">{p.email}</span>}</th>
              <td className="py-2.5 pr-4 text-right font-bold">{num(p.amount)} {unit}</td>
              <td className="w-24 py-2.5 text-right text-soft">{p.proofs} {p.proofs === 1 ? 'proof' : 'proofs'}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  )
}

/** The same drive again: it starts today and lasts as long as last time. */
function again(d: Page): Drive {
  const days = Math.round((Date.parse(d.ends_on) - Date.parse(d.starts_on)) / 86_400_000)
  return { ...d, starts_on: today(), ends_on: today(days) }
}

const Fields = ({ d }: { d?: Drive }) => (
  <>
    <Input label="Name" name="title" defaultValue={d?.title} required minLength={2} maxLength={100} placeholder="Mangrove planting, Kuala Selangor" />
    <Area label="What should be in the photo?" name="about" defaultValue={d?.about} maxLength={1000} hint="Clear instructions mean fewer rejected photos. For example: weigh the bag first, and keep the scale in view." />
    <div className="grid gap-5 sm:grid-cols-2">
      <Input label="What you're counting" name="unit" defaultValue={d?.unit} required maxLength={30} placeholder="trees" hint="Such as trees, kg of litter, or litres of oil." />
      <Input label="Goal (optional)" name="goal" type="number" inputMode="decimal" min="0.01" step="0.01" max="1000000" defaultValue={d?.goal ?? ''} />
      <Input label="First day" name="starts_on" type="date" required defaultValue={d?.starts_on ?? today()} />
      <Input label="Last day" name="ends_on" type="date" required defaultValue={d?.ends_on ?? today(30)} />
    </div>
  </>
)
const values = (f: FormData) => ({ ...Object.fromEntries(f), goal: f.get('goal') ? Number(f.get('goal')) : null })

export function NewDrive() {
  const { slug } = useParams()
  const like = useSearchParams()[0].get('like')
  return like ? <Repeat id={like} slug={slug!} /> : <DriveForm slug={slug!} />
}

function Repeat({ id, slug }: { id: string; slug: string }) {
  const { data: d, error, again: retry } = useLoad<Page>(`/drives/${encodeURIComponent(id)}`)
  if (error) return <Failed error={error} again={retry} />
  return d ? <DriveForm slug={slug} d={again(d)} /> : <Wait />
}

function DriveForm({ slug, d }: { slug: string; d?: Drive }) {
  const go = useNavigate()
  return (
    <div className="page-narrow">
      <Title>Start a drive</Title>
      <h1>Start a drive</h1>
      {d && <p className="mt-3">This is a copy of {d.title}. Check the dates, and change anything else that's different this time.</p>}
      <div className="sheet mt-6">
        <Form button="Start drive" busy="Starting…" onSend={async (f) => {
          const { id } = await api<{ id: number }>(`/groups/${slug}/drives`, 'POST', values(f))
          go(`/d/${id}`)
        }}><Fields d={d} /></Form>
      </div>
    </div>
  )
}

export function Poster() {
  const { id } = useParams()
  const { data: d, error, again } = useLoad<Page>(`/drives/${id}`)
  if (error) return <Failed error={error} again={again} />
  if (!d) return <Wait />
  if (!d.join_code)
    return (
      <div className="page-narrow space-y-5">
        <Title>Poster</Title>
        <h1>Only organisers can make this poster</h1>
        <p>It holds the invite to {d.group.name}.</p>
        <Link className="btn" to={`/d/${id}`}>See the drive</Link>
      </div>
    )
  // One page whatever was typed: the more words, the smaller they print.
  const words = d.group.name.length + d.title.length * 3 + d.about.length + d.about.split('\n').length * 40
  const [name, title, text, qr, pad] =
    words < 330
      ? ['print:text-2xl', 'print:text-6xl', 'print:text-2xl', 'print:size-[11cm]', 'print:p-8']
      : words < 750
        ? ['print:text-xl', 'print:text-5xl', 'print:text-lg', 'print:size-[9cm]', 'print:p-6']
        : ['print:text-lg', 'print:text-3xl', 'print:text-sm', 'print:size-[6.5cm]', 'print:p-5']
  return (
    <div className="page-narrow">
      <Title>{`Poster for ${d.title}`}</Title>
      <div className="no-print mb-8 space-y-4">
        <p>Put this up where people meet. Scanning it lets them join {d.group.name} and takes them straight to the form for this drive.</p>
        <p>If you make a new invite link for the group, posters you already printed stop working.</p>
        <button className="btn" onClick={() => print()}>Print poster</button>
      </div>
      <article className="overflow-hidden rounded-lg bg-white">
        <div className={`bg-tag px-7 pt-8 pb-6 ${pad}`}>
          <p className={`text-lg font-bold ${name}`}>{d.group.name}</p>
          <h1 className={`mt-1 text-[clamp(2rem,1.4rem+3vw,3.2rem)] ${title}`}>{d.title}</h1>
          <p className={`mt-2 text-lg ${name}`}>{span(d.starts_on, d.ends_on)}</p>
        </div>
        <div className={`grid items-center gap-7 p-7 sm:grid-cols-[13rem_1fr] print:grid-cols-1 print:justify-items-center print:gap-5 print:text-center ${pad}`}>
          <Qr className={`size-52 ${qr}`} label="QR code to join and send proof" text={`${location.origin}/join/${d.join_code}?d=${d.id}`} />
          <div>
            <h2 className="text-2xl print:text-3xl">Did your part? Scan and send a photo.</h2>
            {d.about && <p className={`mt-3 text-lg whitespace-pre-line ${text}`}>{d.about}</p>}
          </div>
        </div>
        <p className="px-7 pb-7 print:text-center print:text-sm">No signal here? Scan and sign up first where you have some. After that the form works without it, and your proof is sent when you're back online.</p>
      </article>
    </div>
  )
}

export function EditDrive() {
  const { id } = useParams()
  const go = useNavigate()
  const { data: d, error, again } = useLoad<Page>(`/drives/${id}`)
  if (error) return <Failed error={error} again={again} />
  if (!d) return <Wait />
  return (
    <div className="page-narrow">
      <Title>Edit drive</Title>
      <h1>Edit drive</h1>
      <div className="sheet mt-6">
        <Form button="Save changes" onSend={async (f) => {
          await api(`/drives/${id}`, 'PATCH', values(f))
          go(`/d/${id}`)
        }}><Fields d={d} /></Form>
      </div>
      {d.can_delete && (
        <div className="mt-6">
          <Confirm look="btn-stop" label="Delete drive" question="This also deletes any proof that is waiting to be checked. It can't be undone." yes="Delete drive" run={async () => {
            await api(`/drives/${id}`, 'DELETE')
            go(`/g/${d.group.slug}`)
          }} />
        </div>
      )}
    </div>
  )
}

/** What was filled in last time. */
type Was = Pick<Proof, 'amount' | 'done_on' | 'review_note'> & { note?: string; is_public?: boolean; team: boolean }

export function SendProof() {
  const { id } = useParams()
  const { me, refresh } = useMe()
  const go = useNavigate()
  const { data: d, error, again } = useLoad<Page>(`/drives/${id}`)
  const [file, setFile] = useState<File | null>(null)
  const [before, setBefore] = useState<File | null>(null)
  const old = useSearchParams()[0].get('again')
  const [was, setWas] = useState<Was | null>()
  const [missing, setMissing] = useState(0)
  const [slow, setSlow] = useState(false)
  const left = useRef(false)
  useEffect(() => {
    left.current = false
    return () => {
      left.current = true
    }
  }, [])
  useEffect(() => {
    if (!old) return
    api<Proof>(`/proofs/${encodeURIComponent(old)}`)
      .then((p): Was => ({ ...p, team: p.team.length > 0 }))
      // Without a connection, the saved list still knows most of it.
      .catch(async (): Promise<Was | null> => {
        const p = (await api<MyProof[]>('/my/proofs')).find((x) => x.code === old)
        return p ? { ...p, team: p.people > 1 } : null
      })
      .then(setWas, () => setWas(null))
  }, [old])
  if (error) return <Failed error={error} again={again} />
  if (!d || (old && was === undefined)) return <Wait />
  if (!d.role)
    return (
      <div className="page-narrow space-y-5">
        <Title>Send proof</Title>
        <h1>Join the group first</h1>
        <p>Only members of {d.group.name} can send proof to this drive. Ask an organiser for an invite link.</p>
        <Link className="btn" to={`/d/${id}`}>Back to the drive</Link>
      </div>
    )
  if (d.starts_on > today())
    return (
      <div className="page-narrow space-y-5">
        <Title>Send proof</Title>
        <h1>This drive hasn't started</h1>
        <p>You can send proof to {d.title} from {day(d.starts_on)}.</p>
        <Link className="btn" to={`/d/${id}`}>See the drive</Link>
      </div>
    )
  const last = d.ends_on < today() ? d.ends_on : today()
  return (
    <div className="page-narrow">
      <Title>Send proof</Title>
      <h1>Send proof</h1>
      <p className="mt-3"><Link className="link" to={`/d/${id}`}>{d.title}</Link></p>
      {d.about && <p className="mt-3 whitespace-pre-line">{d.about}</p>}
      {was && (
        <div className="mt-6 rounded-lg bg-tag-2 px-5 pt-4 pb-3">
          <p>The organiser wrote: “{was.review_note}”</p>
          <p className="mt-1 text-sm">What you filled in last time is below. Fix what's needed and choose the photo again.{was.team && ' Your team stays on it.'}</p>
        </div>
      )}
      <div className="sheet mt-6">
        <Form button="Send proof" busy="Sending…" onSend={async (f) => {
          if (!file) return setMissing(missing + 1)
          const body = new FormData()
          for (const k of ['amount', 'done_on', 'note']) body.set(k, f.get(k)!)
          body.set('is_public', String(f.get('is_public') === 'on'))
          body.set('photo', file)
          if (before) body.set('before', before)
          if (old) body.set('again', old)
          const t = setTimeout(setSlow, 12_000, true)
          try {
            const code = await send(me!.email, d, body, file, before)
            if (left.current) return
            // Still on this device: the start page shows it, or asks them to sign in first.
            if (!code) await refresh()
            go(code ? `/p/${code}` : '/')
          } finally {
            clearTimeout(t)
            setSlow(false)
          }
        }} extra={slow && (
          <div className="w-full" role="status">
            <p>This is taking a while. Your proof is saved on this device, so you don't have to wait here.</p>
            <button type="button" className="btn-quiet mt-3" onClick={() => go('/')}>Leave it to send by itself</button>
          </div>
        )}>
          <PhotoPicker missing={missing} label="Photo" alt="The photo you chose" file={file} onPick={setFile} />
          <PhotoPicker small label="Before photo (optional)" alt="The before photo you chose" file={before} onPick={setBefore} hint="If you took one before you started, add it to show what changed." />
          <div className="grid gap-5 sm:grid-cols-2">
            <Input label={`How many ${d.unit}?`} name="amount" type="number" inputMode="decimal" min="0.01" step="0.01" max="1000000" required defaultValue={was?.amount} />
            <Input label="Day you did it" name="done_on" type="date" required min={d.starts_on} max={last} defaultValue={was?.done_on ?? last} />
          </div>
          <Area label="Note for the organiser (optional)" name="note" defaultValue={was?.note} maxLength={500} hint="Anything that helps them check it, like where it was. It also shows on the proof's page." />
          <label className="flex gap-3">
            <input type="checkbox" name="is_public" defaultChecked={was?.is_public} className="mt-0.5 size-6 shrink-0 accent-leaf" />
            <span><strong>Show my photo and name on the group's public page.</strong> If you leave this off, only people you give the proof's link to can see it.</span>
          </label>
          <p>Did you do this with others? Send it once. On the next page you get a link they can use to add their names.</p>
          <p className="text-sm text-soft">Your certificate will say {me?.name}. Location and camera details are removed from the photo. Keep the original: it can prove later that the photo is yours.</p>
        </Form>
      </div>
    </div>
  )
}

type Picker = { label: string; alt: string; hint?: string; small?: boolean; /** Goes up each time someone sends the form without it. */ missing?: number; file: File | null; onPick: (f: File | null) => void }

const MOST = 20 << 20

function PhotoPicker({ label, alt, hint, small, missing = 0, file, onPick }: Picker) {
  const id = useId()
  const [url, setUrl] = useState('')
  const [bad, setBad] = useState('')
  const input = useRef<HTMLInputElement>(null)
  const [over, setOver] = useState(false)
  useEffect(() => {
    if (!file) return
    const u = URL.createObjectURL(file)
    setUrl(u)
    return () => URL.revokeObjectURL(u)
  }, [file])
  useEffect(() => {
    if (missing) input.current?.focus()
  }, [missing])
  function pick(f?: File) {
    if (!f) return
    const big = f.size > MOST
    setBad(big ? `${f.name} is over 20 MB. Choose a smaller photo.` : '')
    onPick(big ? null : f)
  }
  function drop(e: DragEvent) {
    e.preventDefault()
    setOver(false)
    pick(e.dataTransfer.files[0])
  }
  return (
    <div>
      <p className="mb-1 font-bold" id={id}>{label}</p>
      {hint && <p className="mb-2 text-sm text-soft">{hint}</p>}
      <label
        onDragOver={(e) => { e.preventDefault(); setOver(true) }}
        onDragLeave={() => setOver(false)}
        onDrop={drop}
        className={`relative grid ${small ? 'min-h-24' : 'min-h-52'} cursor-pointer place-items-center overflow-hidden rounded-md border-2 border-dashed text-center has-focus-visible:outline-3 has-focus-visible:outline-offset-2 has-focus-visible:outline-leaf-2 ${over ? 'border-leaf bg-tag-2' : 'border-leaf-2 bg-mist'}`}
      >
        <input ref={input} type="file" accept="image/*" aria-labelledby={id} className="absolute inset-0 cursor-pointer opacity-0" onChange={(e) => {
          pick(e.target.files?.[0])
          // So the same file can be chosen again after a problem.
          e.target.value = ''
        }} />
        {file && url ? (
          <>
            <img src={url} alt={alt} className="max-h-96 w-full object-contain" onError={() => {
              setBad(`This browser can't open ${file.name}. Choose a JPEG, PNG or WebP photo.`)
              onPick(null)
            }} />
            <span className="pointer-events-none absolute right-3 bottom-3 rounded-md bg-white px-3 pt-1.5 pb-1 font-bold">Change photo</span>
          </>
        ) : (
          <span className={small ? 'p-4' : 'p-6'}><span className="link">Take or choose a photo</span><span className="mt-1 block text-sm text-soft">JPEG, PNG or WebP, up to 20 MB</span></span>
        )}
      </label>
      {small && file && <button type="button" className="link min-h-11" onClick={() => { onPick(null); setBad('') }}>Remove this photo</button>}
      {(bad || (missing > 0 && !file)) && <div className="mt-2"><Problem>{bad || 'Add a photo first.'}</Problem></div>}
    </div>
  )
}
