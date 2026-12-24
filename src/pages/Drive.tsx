import { useEffect, useState, type DragEvent } from 'react'
import { Link, useNavigate, useParams } from 'react-router-dom'
import { api, day, today, unreachable, useLoad, type Drive, type DrivePage as Page } from '../api'
import { useMe } from '../me'
import { keep } from '../outbox'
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
          <p className="mt-2 text-soft">{day(d.starts_on)} to {day(d.ends_on)}</p>
          {d.about && <p className="mt-4 max-w-xl text-lg whitespace-pre-line">{d.about}</p>}
          <div className="no-print mt-6 flex flex-wrap gap-3 empty:hidden">
            {d.role && !soon && <Link className="btn-tag" to={`/d/${id}/send`}>Send proof</Link>}
            {d.role === 'organiser' && (
              <>
                <Link className="btn-quiet" to={`/d/${id}/poster`}>Make a poster</Link>
                <button className="btn-quiet" onClick={() => print()}>Print report</button>
                <Link className="btn-quiet" to={`/d/${id}/edit`}>Edit drive</Link>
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
      <section>
        <h2 className="mb-4">Approved photos</h2>
        {d.wall.length ? <Wall items={d.wall} /> : <p>None to show yet. Photos appear here once they're approved, if the person who took them agrees.</p>}
      </section>
    </div>
  )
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
  const go = useNavigate()
  return (
    <div className="page-narrow">
      <Title>Start a drive</Title>
      <h1>Start a drive</h1>
      <div className="sheet mt-6">
        <Form button="Start drive" busy="Starting…" onSend={async (f) => {
          const { id } = await api<{ id: number }>(`/groups/${slug}/drives`, 'POST', values(f))
          go(`/d/${id}`)
        }}><Fields /></Form>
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
  const dates = d.starts_on === d.ends_on ? day(d.starts_on) : `${day(d.starts_on)} to ${day(d.ends_on)}`
  return (
    <div className="page-narrow">
      <Title>{`Poster for ${d.title}`}</Title>
      <div className="no-print mb-8 space-y-4">
        <p>Put this up where people meet. Scanning it lets them join {d.group.name} and takes them straight to the form for this drive.</p>
        <p>If you make a new invite link for the group, posters you already printed stop working.</p>
        <button className="btn" onClick={() => print()}>Print poster</button>
      </div>
      <article className="overflow-hidden rounded-lg bg-white">
        <div className="bg-tag px-7 pt-8 pb-6 print:px-10 print:pt-12 print:pb-9">
          <p className="text-lg font-bold print:text-2xl">{d.group.name}</p>
          <h1 className="mt-1 text-[clamp(2rem,1.4rem+3vw,3.2rem)] print:text-6xl">{d.title}</h1>
          <p className="mt-2 text-lg print:text-2xl">{dates}</p>
        </div>
        <div className="grid items-center gap-7 p-7 sm:grid-cols-[13rem_1fr] print:grid-cols-1 print:justify-items-center print:gap-9 print:p-10 print:text-center">
          <Qr className="size-52 print:size-[10cm]" label="QR code to join and send proof" text={`${location.origin}/join/${d.join_code}?d=${d.id}`} />
          <div>
            <h2 className="text-2xl print:text-4xl">Did your part? Scan and send a photo.</h2>
            {d.about && <p className="mt-3 text-lg whitespace-pre-line print:text-2xl">{d.about}</p>}
          </div>
        </div>
        <p className="px-7 pb-7 print:px-10 print:text-center print:text-lg">No signal here? Scan and sign up first where you have some. After that the form works without it, and your proof is sent when you're back online.</p>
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
      {d.proofs === 0 && (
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

export function SendProof() {
  const { id } = useParams()
  const { me } = useMe()
  const go = useNavigate()
  const { data: d, error, again } = useLoad<Page>(`/drives/${id}`)
  const [file, setFile] = useState<File | null>(null)
  if (error) return <Failed error={error} again={again} />
  if (!d) return <Wait />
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
      <div className="sheet mt-6">
        <Form button="Send proof" busy="Sending…" onSend={async (f) => {
          if (!file) throw new Error('Add a photo first.')
          const body = new FormData()
          for (const k of ['amount', 'done_on', 'note']) body.set(k, f.get(k)!)
          body.set('is_public', String(f.get('is_public') === 'on'))
          body.set('photo', file)
          try {
            const { code } = await api<{ code: string }>(`/drives/${id}/proofs`, 'POST', body)
            go(`/p/${code}`)
          } catch (e) {
            if (!unreachable(e)) throw e
            await keep(me!.email, d, body, file)
            go('/')
          }
        }}>
          <PhotoPicker file={file} onPick={setFile} />
          <div className="grid gap-5 sm:grid-cols-2">
            <Input label={`How many ${d.unit}?`} name="amount" type="number" inputMode="decimal" min="0.01" step="0.01" max="1000000" required />
            <Input label="Day you did it" name="done_on" type="date" required min={d.starts_on} max={last} defaultValue={last} />
          </div>
          <Area label="Note for the organiser (optional)" name="note" maxLength={500} hint="Anything that helps them check it, like where it was. It also shows on the proof's page." />
          <label className="flex gap-3">
            <input type="checkbox" name="is_public" className="mt-0.5 size-6 shrink-0 accent-leaf" />
            <span><strong>Show my photo and name on the group's public page.</strong> If you leave this off, only people you give the proof's link to can see it.</span>
          </label>
          <p className="text-sm text-soft">Your certificate will say {me?.name}. Location and camera details are removed from the photo. Keep the original: it can prove later that the photo is yours.</p>
        </Form>
      </div>
    </div>
  )
}

function PhotoPicker({ file, onPick }: { file: File | null; onPick: (f: File | null) => void }) {
  const [url, setUrl] = useState('')
  const [bad, setBad] = useState(false)
  const [over, setOver] = useState(false)
  useEffect(() => {
    if (!file) return
    const u = URL.createObjectURL(file)
    setUrl(u)
    return () => URL.revokeObjectURL(u)
  }, [file])
  function pick(f?: File) {
    if (!f) return
    setBad(false)
    onPick(f)
  }
  function drop(e: DragEvent) {
    e.preventDefault()
    setOver(false)
    pick(e.dataTransfer.files[0])
  }
  return (
    <div>
      <p className="mb-1 font-bold" id="photo-label">Photo</p>
      <label
        onDragOver={(e) => { e.preventDefault(); setOver(true) }}
        onDragLeave={() => setOver(false)}
        onDrop={drop}
        className={`relative grid min-h-52 cursor-pointer place-items-center overflow-hidden rounded-md border-2 border-dashed text-center has-focus-visible:outline-3 has-focus-visible:outline-offset-2 has-focus-visible:outline-leaf-2 ${over ? 'border-leaf bg-tag-2' : 'border-leaf-2 bg-mist'}`}
      >
        <input type="file" accept="image/*" aria-labelledby="photo-label" className="absolute inset-0 cursor-pointer opacity-0" onChange={(e) => pick(e.target.files?.[0])} />
        {file && url && !bad ? (
          <>
            <img src={url} alt="The photo you chose" className="max-h-96 w-full object-contain" onError={() => setBad(true)} />
            <span className="pointer-events-none absolute right-3 bottom-3 rounded-md bg-white px-3 pt-1.5 pb-1 font-bold">Change photo</span>
          </>
        ) : (
          <span className="p-6"><span className="link">Take or choose a photo</span><span className="mt-1 block text-sm text-soft">JPEG, PNG or WebP, up to 20 MB</span></span>
        )}
      </label>
      {bad && <div className="mt-2"><Problem>This browser can't open {file?.name}. Choose a JPEG, PNG or WebP photo.</Problem></div>}
    </div>
  )
}
