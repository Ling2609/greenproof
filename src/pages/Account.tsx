import { useState } from 'react'
import { Link, Navigate, useNavigate, useParams, useSearchParams } from 'react-router-dom'
import { api, message, useLoad, type Site } from '../api'
import { teamToReturnTo, useMe } from '../me'
import { StillHere } from '../Offline'
import { clearSaved, dropAll, kept } from '../outbox'
import { Form, Input, Problem, Said, Title, Wait } from '../ui'

/** Only ever sends people to a page on this site. */
function useNext() {
  const [q] = useSearchParams()
  const next = q.get('next') ?? '/'
  // The address bar drops tabs and line breaks, so the finished address is what counts.
  const to = URL.canParse(next, location.origin) ? new URL(next, location.origin) : null
  return to?.origin === location.origin && next.startsWith('/') ? to.pathname + to.search : '/'
}
const keep = (next: string) => (next === '/' ? '' : `?next=${encodeURIComponent(next)}`)

export function SignIn() {
  const { me, refresh } = useMe()
  const next = useNext()
  const { data: site } = useLoad<Site>('/site')
  if (me) return <Navigate to={next} replace />
  return (
    <div className="page-narrow">
      <Title>Sign in</Title>
      <h1>Sign in</h1>
      <div className="mt-4 empty:hidden"><StillHere /></div>
      <div className="sheet mt-6">
        <Form
          button="Sign in"
          busy="Signing in…"
          onSend={async (f) => {
            await api('/signin', 'POST', { email: f.get('email'), password: f.get('password') })
            await refresh()
          }}
        >
          <Input label="Email" name="email" type="email" autoComplete="email" required />
          <Input label="Password" name="password" type="password" autoComplete="current-password" required />
        </Form>
        {site && <p className="mt-4">{site.mail ? <Link className="link" to="/forgot">Forgot your password?</Link> : 'Forgot your password? Ask whoever runs this site for a reset link.'}</p>}
      </div>
      <p className="mt-5">New here? <Link className="link" to={'/signup' + keep(next)}>Create an account</Link></p>
    </div>
  )
}

export function SignUp() {
  const { me, refresh } = useMe()
  const next = useNext()
  const { data: site } = useLoad<Site>('/site')
  if (me) return <Navigate to={next} replace />
  return (
    <div className="page-narrow">
      <Title>Create an account</Title>
      <h1>Create an account</h1>
      <div className="sheet mt-6">
        {site?.invite_only && !next.startsWith('/join/') && <p className="mb-5 font-bold">You need an invite link from a group to sign up here. Open the link, then create your account.</p>}
        <Form
          button="Create account"
          busy="Creating…"
          onSend={async (f) => {
            await api('/signup', 'POST', { ...Object.fromEntries(f), invite: next.match(/^\/join\/(\w+)(\?|$)/)?.[1] ?? '' })
            await refresh()
          }}
        >
          <Input label="Name" name="name" autoComplete="name" required maxLength={80} hint="This goes on your certificates, so use the name people know you by." />
          <Input label="Email" name="email" type="email" autoComplete="email" required hint="Only organisers of groups you join can see it." />
          <Input label="Password" name="password" type="password" autoComplete="new-password" required minLength={10} hint="At least 10 characters." />
        </Form>
      </div>
      <p className="mt-5">Already have one? <Link className="link" to={'/signin' + keep(next)}>Sign in</Link></p>
    </div>
  )
}

export function Forgot() {
  const [sent, setSent] = useState('')
  return (
    <div className="page-narrow">
      <Title>Forgot your password</Title>
      <h1>{sent ? 'Check your email' : 'Forgot your password'}</h1>
      {sent ? (
        <p className="mt-4" role="status">If {sent} has an account, a link to choose a new password is on its way. It works for 24 hours. Look in your spam folder if it isn't there in a few minutes.</p>
      ) : (
        <div className="sheet mt-6">
          <Form button="Send me a link" busy="Sending…" onSend={async (f) => {
            await api('/forgot', 'POST', { email: f.get('email') })
            setSent(String(f.get('email')))
          }}>
            <Input label="Email" name="email" type="email" autoComplete="email" required />
          </Form>
        </div>
      )}
    </div>
  )
}

export function Reset() {
  const { refresh } = useMe()
  const go = useNavigate()
  return (
    <div className="page-narrow">
      <Title>Choose a new password</Title>
      <h1>Choose a new password</h1>
      <div className="sheet mt-6">
        <Form
          button="Save password"
          onSend={async (f) => {
            await api('/reset', 'POST', { token: location.hash.slice(1), password: f.get('password') })
            await refresh()
            go('/', { replace: true })
          }}
        >
          <Input label="New password" name="password" type="password" autoComplete="new-password" required minLength={10} hint="At least 10 characters. You will be signed out everywhere else." />
        </Form>
      </div>
    </div>
  )
}

export function ConfirmEmails() {
  const [done, setDone] = useState(false)
  return (
    <div className="page-narrow space-y-6">
      <Title>Turn on emails</Title>
      <h1>{done ? 'Emails are on' : 'Turn on emails'}</h1>
      <p role="status">{done ? 'You can turn them off on your account page.' : "You'll hear when your proof is checked, and when proof starts waiting in a group you organise."}</p>
      {!done && (
        <Form button="Turn emails on" onSend={async () => {
          await api('/confirm', 'POST', { token: location.hash.slice(1) })
          setDone(true)
        }}>{null}</Form>
      )}
    </div>
  )
}

export function Join() {
  const { code = '' } = useParams()
  const [q] = useSearchParams()
  const { me } = useMe()
  const go = useNavigate()
  const { data, error } = useLoad<{ slug: string; name: string }>(`/join/${encodeURIComponent(code)}`)
  if (error) return <div className="page-narrow space-y-5"><Title>Invite</Title><h1>This invite doesn't work</h1><Problem>{error.message}</Problem></div>
  if (!data || me === undefined) return <Wait />
  // A drive's poster adds the drive, so people land on its form.
  const drive = /^\d+$/.test(q.get('d') ?? '') ? q.get('d') : null
  const there = drive ? `/d/${drive}/send` : `/g/${data.slug}`
  if (me?.groups.some((g) => g.slug === data.slug)) return <Navigate to={there} replace />
  const next = '?next=' + encodeURIComponent(`/join/${code}${drive ? `?d=${drive}` : ''}`)
  return (
    <div className="page-narrow">
      <Title>{`Join ${data.name}`}</Title>
      <h1>Join {data.name}</h1>
      <div className="sheet mt-6 space-y-5">
        <p>You'll be able to send photo proof to its drives. Its organisers will see your name and email.</p>
        {me ? (
          <Form button="Join" busy="Joining…" onSend={async () => {
            await api(`/join/${code}`, 'POST', {})
            go(teamToReturnTo() ?? there)
          }}>{null}</Form>
        ) : (
          <div className="flex flex-wrap gap-3">
            <Link className="btn" to={'/signup' + next}>Create an account to join</Link>
            <Link className="btn-quiet" to={'/signin' + next}>I have an account</Link>
          </div>
        )}
      </div>
    </div>
  )
}

export function Account() {
  const { me, refresh } = useMe()
  const go = useNavigate()
  const { data: site } = useLoad<Site>('/site')
  const [saved, setSaved] = useState('')
  const [round, setRound] = useState(0)
  const [problem, setProblem] = useState('')
  if (!me) return <Wait />
  async function signOut() {
    const n = (await kept(me!.email)).length
    if (n && !confirm(`${n === 1 ? '1 proof is' : `${n} proofs are`} still waiting on this device and won't be sent until you sign in here again. Sign out anyway?`)) return
    try {
      await api('/signout', 'POST', {})
    } catch (e) {
      return setProblem(`You're still signed in. ${message(e)}`)
    }
    await clearSaved()
    // Off this page first, or it would ask them to sign in again.
    go('/')
    await refresh()
  }
  return (
    <div className="page-narrow space-y-6">
      <Title>Account</Title>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h1>Account</h1>
        <button className="btn-quiet" onClick={signOut}>Sign out</button>
      </div>
      {problem && <Problem>{problem}</Problem>}
      <p>Signed in as {me.email}</p>
      <Said>{saved}</Said>
      <section className="sheet">
        <h2 className="mb-4">Name</h2>
        <Form button="Save name" onSend={async (f) => {
          setSaved('')
          await api('/me', 'PATCH', { name: f.get('name') })
          await refresh()
          setSaved('Name saved.')
        }}>
          <Input label="Your name" name="name" defaultValue={me.name} autoComplete="name" required maxLength={80} hint="Changes apply to proof you send from now on. Certificates you already have keep the name they were approved with." />
        </Form>
      </section>
      <section className="sheet">
        <h2 className="mb-4">Password</h2>
        <Form key={round} button="Change password" onSend={async (f) => {
          setSaved('')
          await api('/me', 'PATCH', { current: f.get('current'), password: f.get('password') })
          setSaved('Password changed. Your other devices are signed out.')
          setRound(round + 1)
        }}>
          <Input label="Current password" name="current" type="password" autoComplete="current-password" required />
          <Input label="New password" name="password" type="password" autoComplete="new-password" required minLength={10} hint="At least 10 characters." />
        </Form>
      </section>
      {site?.mail && (
        <section className="sheet">
          <h2 className="mb-3">Emails</h2>
          <p className="mb-4">{me.notify ? 'You get an email when your proof is checked, and when proof starts waiting in a group you organise.' : 'Get an email when your proof is checked, and when proof starts waiting in a group you organise.'}</p>
          <Form look="btn-quiet" button={me.notify ? 'Turn emails off' : 'Turn emails on'} onSend={async () => {
            setSaved('')
            await api('/me/notify', 'POST', { on: !me.notify })
            await refresh()
            setSaved(me.notify ? 'Emails are off.' : `Almost done. Open the link we sent to ${me.email}.`)
          }}>{null}</Form>
        </section>
      )}
      <details className="sheet">
        <summary className="cursor-pointer text-xl font-extrabold">Delete my account</summary>
        <div className="mt-4 space-y-4">
          <p>This deletes your account, your photos and your name from every proof, and your certificates stop showing who earned them. Amounts already approved still count in your groups' totals. It can't be undone.</p>
          <Form look="btn-stop" button="Delete my account" busy="Deleting…" onSend={async (f) => {
            setSaved('')
            await api('/me/delete', 'POST', { password: f.get('password') })
            await Promise.all([clearSaved(), dropAll(me.email)])
            go('/', { state: { said: 'Your account was deleted.' } })
            await refresh()
          }}>
            <Input label="Your password" name="password" type="password" autoComplete="current-password" required />
          </Form>
        </div>
      </details>
    </div>
  )
}

