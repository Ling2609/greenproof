import { useState } from 'react'
import { Link, useNavigate, useParams } from 'react-router-dom'
import { api, day, message, today, useLoad, type Drive, type Group, type Member } from '../api'
import { useMe } from '../me'
import { Area, Confirm, Failed, Form, Input, Problem, Progress, Said, Title, Wait, Wall } from '../ui'

export function NewGroup() {
  const go = useNavigate()
  return (
    <div className="page-narrow">
      <Title>Start a group</Title>
      <h1>Start a group</h1>
      <p className="mt-3">You'll be its organiser: you set up drives, invite people, and check their proof.</p>
      <div className="sheet mt-6">
        <Form button="Start group" busy="Starting…" onSend={async (f) => {
          const { slug } = await api<{ slug: string }>('/groups', 'POST', Object.fromEntries(f))
          go(`/g/${slug}`)
        }}>
          <Fields />
        </Form>
      </div>
    </div>
  )
}

const Fields = ({ g }: { g?: Group }) => (
  <>
    <Input label="Group name" name="name" defaultValue={g?.name} required minLength={2} maxLength={80} />
    <Area label="What it does" name="about" defaultValue={g?.about} maxLength={600} hint="The group's name, drives and totals are public." />
  </>
)

export function GroupPage() {
  const { slug } = useParams()
  const { data: g, error, again } = useLoad<Group>(`/groups/${slug}`)
  if (error) return <Failed error={error} again={again} />
  if (!g) return <Wait />
  const now = today()
  const open = g.drives.filter((d) => d.ends_on >= now)
  const over = g.drives.filter((d) => d.ends_on < now)
  return (
    <div className="page space-y-10">
      <Title>{g.name}</Title>
      <header>
        <h1>{g.name}</h1>
        {g.about && <p className="mt-3 max-w-2xl text-lg whitespace-pre-line">{g.about}</p>}
      </header>
      <section>
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <h2>Drives</h2>
          {g.role === 'organiser' && <Link className="btn" to={`/g/${slug}/new-drive`}>Start a drive</Link>}
        </div>
        {g.drives.length === 0 && (
          <p className="sheet">
            {g.role === 'organiser'
              ? 'A drive is one thing you count together, like trees planted this month. Start one, then invite people below.'
              : 'No drives yet. They will show here once an organiser starts one.'}
          </p>
        )}
        <Drives list={open} role={g.role} />
        {over.length > 0 && <h3 className="mt-8 mb-3">Finished</h3>}
        <Drives list={over} role={g.role} />
      </section>
      {g.wall.length > 0 && (
        <section>
          <h2 className="mb-4">Approved photos</h2>
          <Wall items={g.wall} showDrive />
        </section>
      )}
      {g.role === 'organiser' && <Manage g={g} again={again} />}
      {g.role === 'member' && <Leave g={g} />}
    </div>
  )
}

function Drives({ list, role }: { list: Drive[]; role: Group['role'] }) {
  return (
    <ul className="space-y-4">
      {list.map((d) => {
        const soon = d.starts_on > today()
        const done = d.ends_on < today()
        return (
          <li key={d.id} className="sheet grid items-center gap-x-8 gap-y-4 sm:grid-cols-[1fr_15rem]">
            <div>
              <h3 className="text-xl"><Link className="hover:underline" to={`/d/${d.id}`}>{d.title}</Link></h3>
              <p className="text-soft">{soon ? `Starts ${day(d.starts_on)}` : `${done ? 'Ended' : 'Until'} ${day(d.ends_on)}`}</p>
              {role && !soon && <Link className="link mt-1 inline-flex min-h-11 items-center" to={`/d/${d.id}/send`}>Send proof</Link>}
            </div>
            <Progress total={d.total} goal={d.goal} unit={d.unit} />
          </li>
        )
      })}
    </ul>
  )
}

function Leave({ g }: { g: Group }) {
  const go = useNavigate()
  return (
    <Confirm label="Leave this group" question="You won't be able to send proof here until you're invited again. Proof you already sent stays." yes="Leave" run={async () => {
      await api(`/groups/${g.slug}/leave`, 'POST', {})
      go('/')
    }} />
  )
}

function Manage({ g, again }: { g: Group; again: () => Promise<void> }) {
  const go = useNavigate()
  const [copied, setCopied] = useState(false)
  const [saved, setSaved] = useState('')
  const invite = `${location.origin}/join/${g.join_code}`
  const organisers = g.members!.filter((m) => m.role === 'organiser').length
  return (
    <section className="space-y-5">
      <h2>Run this group</h2>
      <div className="grid items-start gap-5 md:grid-cols-2">
        <div className="sheet space-y-4">
          <h3>Invite people</h3>
          <p>Anyone with this link can join. Post it in your group chat.</p>
          <input className="field" readOnly aria-label="Invite link" value={invite} onFocus={(e) => e.target.select()} />
          <div className="flex flex-wrap gap-3">
            <button className="btn" onClick={() => navigator.clipboard?.writeText(invite).then(() => setCopied(true))}>{copied ? 'Copied' : 'Copy link'}</button>
            <Confirm label="Make a new link" question="The current link will stop working." yes="Make a new link" run={async () => {
              await api(`/groups/${g.slug}/join-code`, 'POST', {})
              setCopied(false)
              await again()
            }} />
          </div>
        </div>
        <div className="sheet space-y-4">
          <h3>Export</h3>
          <p>Every proof as a spreadsheet, for reports or co-curricular hours. It has names in it, so share it with care.</p>
          <a className="btn-quiet" href={`/api/groups/${g.slug}/export.csv`}>Download spreadsheet</a>
        </div>
      </div>
      <div className="sheet">
        <h3>People</h3>
        {organisers === 1 && <p className="mt-2 max-w-2xl">You're the only organiser. Nobody can approve their own proof, so make a second person an organiser if you want to send any yourself.</p>}
        <ul className="mt-3 divide-y-2 divide-mist">
          {g.members!.map((m) => <Person key={m.id} m={m} g={g} again={again} />)}
        </ul>
      </div>
      <details className="sheet">
        <summary className="cursor-pointer text-lg font-extrabold">Edit name and description</summary>
        <div className="mt-4">
          <Form button="Save changes" onSend={async (f) => {
            setSaved('')
            await api(`/groups/${g.slug}`, 'PATCH', Object.fromEntries(f))
            await again()
            setSaved('Saved.')
          }}><Fields g={g} /></Form>
          <Said>{saved}</Said>
        </div>
      </details>
      <details className="sheet">
        <summary className="cursor-pointer text-lg font-extrabold">Delete this group</summary>
        <div className="mt-4 space-y-4">
          <p>This deletes every drive, proof and photo in it, including certificates people have already shared. The public record keeps its entries. It can't be undone, so download the spreadsheet first if you need the numbers.</p>
          <Form look="btn-stop" button="Delete this group" busy="Deleting…" onSend={async (f) => {
            await api(`/groups/${g.slug}`, 'DELETE', { name: f.get('confirm') })
            go('/')
          }}>
            <Input label={`Type ${g.name} to confirm`} name="confirm" required autoComplete="off" />
          </Form>
        </div>
      </details>
    </section>
  )
}

function Person({ m, g, again }: { m: Member; g: Group; again: () => Promise<void> }) {
  const { refresh } = useMe()
  const [error, setError] = useState('')
  const act = async (method: string, body?: unknown) => {
    setError('')
    try {
      await api(`/groups/${g.slug}/members/${m.id}`, method, body)
      await Promise.all([again(), refresh()])
    } catch (e) {
      setError(message(e))
    }
  }
  return (
    <li className="py-3">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <div className="mr-auto min-w-0">
          <p className="font-bold">{m.name}{m.you && ' (you)'}</p>
          <p className="text-sm text-soft">{m.email}</p>
        </div>
        <label className="sr-only" htmlFor={`role${m.id}`}>Role for {m.name}</label>
        <select id={`role${m.id}`} className="field w-auto" value={m.role!} onChange={(e) => {
          if (m.you && !confirm("You won't be able to run this group any more unless another organiser makes you one again. Go on?")) return
          act('PATCH', { role: e.target.value })
        }}>
          <option value="member">Member</option>
          <option value="organiser">Organiser</option>
        </select>
        {!m.you && <Confirm look="link min-h-11" label="Remove" question={`Remove ${m.name} from the group? Proof they already sent stays. They can come back with the invite link, so make a new one if they shouldn't.`} yes="Remove" run={() => act('DELETE')} />}
      </div>
      {error && <div className="mt-2"><Problem>{error}</Problem></div>}
    </li>
  )
}
