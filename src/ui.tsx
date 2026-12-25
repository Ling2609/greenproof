import { useEffect, useId, useRef, useState, type FormEvent, type InputHTMLAttributes, type ReactNode, type TextareaHTMLAttributes } from 'react'
import { Link, Navigate, useLocation, useNavigate } from 'react-router-dom'
import { encode } from 'uqr'
import { ApiError, message, num, others, photo, type WallItem } from './api'
import { useMe } from './me'

export function Title({ children }: { children: string }) {
  useEffect(() => {
    document.title = children === 'GreenProof' ? children : `${children} | GreenProof`
  }, [children])
  return null
}

export function Problem({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="rounded-md border-2 border-stop bg-stop-bg px-4 pt-3 pb-2.5 font-semibold text-stop">
      {children}
    </p>
  )
}

export const Wait = () => (
  <p className="page text-soft" role="status">
    Loading…
  </p>
)

/** What to show when a page could not load. */
export function Failed({ error, again, missing }: { error: ApiError; again: () => void; missing?: string }) {
  return (
    <div className="page-narrow space-y-4">
      <Title>{error.status === 404 ? 'Not found' : 'Problem'}</Title>
      <h1>{error.status === 404 ? "This page doesn't exist" : "This page didn't load"}</h1>
      <p>{error.status === 404 ? (missing ?? 'The link may be mistyped, or its owner may have removed it.') : error.message}</p>
      {error.status === 404 ? (
        <Link className="btn" to="/">Go to the start</Link>
      ) : (
        <button className="btn" onClick={again}>Try again</button>
      )}
    </div>
  )
}

type Common = { label: string; hint?: ReactNode }
export function Input({ label, hint, ...rest }: Common & InputHTMLAttributes<HTMLInputElement>) {
  const id = useId()
  return (
    <div>
      <label htmlFor={id} className="mb-1 block font-bold">{label}</label>
      {/* Scrolling past a number must not change it. */}
      <input id={id} className="field" onWheel={rest.type === 'number' ? (e) => e.currentTarget.blur() : undefined} aria-describedby={hint ? id + 'h' : undefined} {...rest} />
      {hint && <p id={id + 'h'} className="mt-1 text-sm text-soft">{hint}</p>}
    </div>
  )
}
export function Area({ label, hint, ...rest }: Common & TextareaHTMLAttributes<HTMLTextAreaElement>) {
  const id = useId()
  return (
    <div>
      <label htmlFor={id} className="mb-1 block font-bold">{label}</label>
      <textarea id={id} rows={3} className="field" aria-describedby={hint ? id + 'h' : undefined} {...rest} />
      {hint && <p id={id + 'h'} className="mt-1 text-sm text-soft">{hint}</p>}
    </div>
  )
}

/** A form that shows its own error and can't be sent twice. */
export function Form(p: {
  onSend: (f: FormData) => Promise<unknown>
  button: string
  busy?: string
  children: ReactNode
  look?: string
  extra?: ReactNode
}) {
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  async function send(e: FormEvent<HTMLFormElement>) {
    e.preventDefault()
    if (busy) return
    setBusy(true)
    setError('')
    try {
      await p.onSend(new FormData(e.currentTarget))
    } catch (x) {
      setError(message(x))
    } finally {
      setBusy(false)
    }
  }
  return (
    // Fixing something clears the last complaint about it.
    <form onSubmit={send} onChange={() => setError('')} onDrop={() => setError('')} className="space-y-5">
      {p.children}
      {error && <Problem>{error}</Problem>}
      <div className="flex flex-wrap gap-3">
        <button className={p.look ?? 'btn'} disabled={busy}>{busy ? (p.busy ?? 'Saving…') : p.button}</button>
        {p.extra}
      </div>
    </form>
  )
}

/** A button that asks once more, in place, before doing something. */
export function Confirm(p: { label: string; question: string; yes: string; run: () => Promise<unknown>; look?: string }) {
  const [asking, setAsking] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  const start = useRef<HTMLButtonElement>(null)
  const was = useRef(false)
  useEffect(() => {
    // The button that had focus is gone, so focus moves to what replaced it.
    if (asking) box.current?.focus()
    else if (was.current) start.current?.focus()
    was.current = asking
  }, [asking])
  if (!asking) return <button ref={start} className={p.look ?? 'btn-quiet'} onClick={() => setAsking(true)}>{p.label}</button>
  return (
    <div ref={box} tabIndex={-1} role="group" aria-label={p.question} className="w-full rounded-md bg-mist p-4 outline-none">
      <p className="mb-3">{p.question}</p>
      <Form
        look="btn-stop"
        button={p.yes}
        onSend={async () => {
          await p.run()
          setAsking(false)
        }}
        extra={<button type="button" className="btn-quiet" onClick={() => setAsking(false)}>Cancel</button>}
      >
        {null}
      </Form>
    </div>
  )
}

export function SignedIn({ children }: { children: ReactNode }) {
  const { me } = useMe()
  const at = useLocation()
  if (me === undefined) return <Wait />
  if (me === null) return <Navigate to={`/signin?next=${encodeURIComponent(at.pathname + at.search)}`} replace />
  return children
}

/** The yellow label, on its side. */
export const Flag = ({ children, big }: { children: ReactNode; big?: boolean }) => (
  <span className={`flag inline-block bg-tag font-extrabold text-ink ${big ? 'px-5 pt-2.5 pr-9 pb-1.5 text-3xl' : 'px-3 pt-1 pr-6 pb-0.5'}`}>
    {children}
  </span>
)

/** A photo, or a plain box that says why there isn't one. */
export function Thumb({ code, className }: { code: string; className: string }) {
  const [lost, setLost] = useState(false)
  if (lost) return <span className={`grid place-items-center rounded-md bg-line p-2 text-center text-sm ${className}`}>Photo didn't load</span>
  return <img src={photo(code, 'thumb')} alt="" loading="lazy" onError={() => setLost(true)} className={`rounded-md bg-line object-cover ${className}`} />
}

/** Names a photo in its corner, when there is one from before and one from after. */
export const Tag = ({ children }: { children: string }) => (
  <span className="pointer-events-none absolute top-3 left-3 rounded-md bg-tag px-3 pt-1.5 pb-1 font-bold text-ink">{children}</span>
)

/** A link to pass on, with a button that copies it. */
export function CopyLink({ label, url }: { label: string; url: string }) {
  const [copied, setCopied] = useState(false)
  const id = useId()
  return (
    <div>
      <label htmlFor={id} className="font-bold">{label}</label>
      <div className="mt-1 flex gap-2">
        <input id={id} readOnly className="field min-w-0" value={url} onFocus={(e) => e.target.select()} />
        <button type="button" className="btn shrink-0" onClick={() => navigator.clipboard?.writeText(url).then(() => setCopied(true))}>{copied ? 'Copied' : 'Copy'}</button>
      </div>
    </div>
  )
}

/** Says that something worked, and stays on screen however far down the page someone is. */
export const Said = ({ children }: { children: ReactNode }) => (
  <p role="status" className="sticky top-3 z-10 rounded-md bg-leaf px-4 pt-3 pb-2.5 font-bold text-white shadow-lg empty:hidden">{children}</p>
)

export function Changed({ claimed, amount, note }: { claimed: number | null; amount: number; note: string }) {
  if (claimed === null) return null
  return <>You sent {num(claimed)}. The organiser changed it to {num(amount)}: “{note}”</>
}

export function Wall({ items, showDrive }: { items: WallItem[]; showDrive?: boolean }) {
  return (
    <ul className="grid grid-cols-2 gap-x-4 gap-y-7 md:grid-cols-3">
      {items.map((w) => (
        <li key={w.code}>
          <Link to={`/p/${w.code}`} className="group block">
            <div className="relative">
              <Thumb code={w.code} className="aspect-4/3 w-full" />
              <span className="absolute bottom-3 left-0"><Flag>{num(w.amount)} {w.unit}</Flag></span>
            </div>
            <p className="mt-2 leading-snug font-bold group-hover:underline">{w.name}{w.others > 0 && ` and ${others(w.others)}`}</p>
            {showDrive && <p className="text-sm leading-snug text-soft">{w.drive}</p>}
          </Link>
        </li>
      ))}
    </ul>
  )
}

export function Progress({ total, goal, unit }: { total: number; goal: number | null; unit: string }) {
  const part = goal ? Math.min(100, (total / goal) * 100) : 0
  return (
    <div>
      <p>
        <strong className="text-2xl font-extrabold">{num(total)}</strong> {unit}
        {goal && <span className="text-soft"> of {num(goal)}</span>}
      </p>
      {goal && (
        <div className="mt-1 h-3 rounded-sm bg-line" role="img" aria-label={`${Math.round(part)}% of the goal`}>
          <div className="h-full rounded-sm bg-leaf-2" style={{ width: `${part}%` }} />
        </div>
      )}
    </div>
  )
}

export function Qr({ text, label = 'QR code for this page', className = 'size-24' }: { text: string; label?: string; className?: string }) {
  const { data, size } = encode(text, { border: 1 })
  let d = ''
  data.forEach((row, y) => row.forEach((on, x) => on && (d += `M${x} ${y}h1v1h-1z`)))
  return <svg viewBox={`0 0 ${size} ${size}`} className={`shrink-0 ${className}`} role="img" aria-label={label} shapeRendering="crispEdges"><path d={d} fill="#000" /></svg>
}

/** For a code printed on a certificate or a summary. */
export function CodeBox() {
  const go = useNavigate()
  const id = useId()
  const [code, setCode] = useState('')
  function look(e: FormEvent) {
    e.preventDefault()
    const c = code.replace(/[^a-z0-9]/gi, '')
    if (c) go(`/p/${c}`)
  }
  return (
    <form onSubmit={look} className="mt-4 flex gap-2">
      <label className="sr-only" htmlFor={id}>Proof code</label>
      <input id={id} className="field min-w-0 uppercase placeholder:text-soft" placeholder="XXXX-XXXX-XXXX" autoComplete="off" value={code} onChange={(e) => setCode(e.target.value)} />
      <button className="btn">Check</button>
    </form>
  )
}
