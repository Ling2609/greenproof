import { useEffect, useState } from 'react'
import { day, num, useLoad, type Anchor, type RecordCopy } from '../api'
import { canCheck, checkRecord, facts } from '../check'
import { CodeBox, Failed, Title, Wait } from '../ui'

const PAGE = 50
const explorer = (a: Anchor) =>
  ['mainnet', 'testnet', 'devnet'].includes(a.network) ? `https://suiscan.xyz/${a.network}/tx/${a.digest}` : null

export default function RecordPage() {
  const { data, error, again } = useLoad<RecordCopy>('/record')
  const [state, setState] = useState<{ of: RecordCopy; wrong: string | null }>()
  const [show, setShow] = useState(PAGE)
  useEffect(() => {
    if (data && canCheck()) checkRecord(data).then((wrong) => setState({ of: data, wrong }))
  }, [data])
  if (error) return <Failed error={error} again={again} />
  if (!data) return <Wait />
  const n = data.entries.length
  const last = data.anchors.at(-1)
  const wrong = state?.of === data ? state.wrong : undefined
  return (
    <div className="page space-y-10">
      <Title>Public record</Title>
      <header className="max-w-2xl">
        <h1>Public record</h1>
        <p className="mt-4 text-lg">Every approval, in order. Each entry is sealed with a code worked out from its contents and the entry before it. Change an old entry and every seal after it stops matching.</p>
        <p className="mt-3">There are no names here. An entry holds a scrambled form of the name that only makes sense together with that person's own proof page.</p>
      </header>

      <section className={`rounded-lg px-5 pt-5 pb-4 ${wrong ? 'bg-stop-bg text-stop' : 'bg-leaf text-white'}`} role="status">
        <h2>
          {!canCheck() ? `${n} entries` : wrong === undefined ? 'Checking…' : wrong ? 'The record has been tampered with' : n === 0 ? 'No entries yet' : `${n === 1 ? 'The only entry is' : `All ${n} entries are`} intact`}
        </h2>
        <p className="mt-1">{!canCheck() ? 'Open this page over https to check them in your browser.' : (wrong ?? 'Your browser recalculated every seal just now.')}</p>
      </section>

      <section className="max-w-md">
        <h2>Check one proof</h2>
        <p className="mt-2">Type the code from a certificate or a summary.</p>
        <CodeBox />
      </section>

      <section className="max-w-2xl space-y-3">
        <h2>Timestamps on Sui</h2>
        {last ? (
          <>
            <p>The seal on entry {last.seq} was written to the Sui blockchain on {day(last.at)}. Nobody, including whoever runs this site, can change anything up to that entry without it showing. Compare this seal with the one in the transaction:</p>
            <p className="rounded-md bg-white p-3 text-sm break-all">{last.hash}</p>
            <p>{explorer(last) ? <a className="link" href={explorer(last)!} target="_blank" rel="noreferrer">Open the transaction</a> : <>Network {last.network}, transaction {last.digest}</>}</p>
          </>
        ) : (
          <p>This site hasn't written a timestamp yet. Until it does, the seals show accidental or partial changes, but whoever runs the site could still rebuild the whole record. If that matters to you, keep your own copy.</p>
        )}
        <a className="btn-quiet" href="/api/record" download="greenproof-record.json">Download a copy</a>
      </section>

      {n > 0 && (
        <section>
          <h2 className="mb-3">Entries</h2>
          <ol className="space-y-2" reversed>
            {[...data.entries].reverse().slice(0, show).map((e) => {
              const f = facts(e)
              const target = f.kind === 'revoke' ? data.entries.find((x) => x.seq < e.seq && facts(x).ref === f.ref)?.seq : null
              return (
                <li key={e.seq} className="grid grid-cols-[3.5rem_1fr] rounded-md bg-white px-4 pt-3 pb-2">
                  <span className="text-xl font-extrabold">{e.seq}</span>
                  <div>
                    <p>{f.kind === 'approve' ? <><strong>{num(f.amount!)} {f.unit}</strong>, {f.drive}, {f.group}</> : <strong className="text-stop">Approval {target} withdrawn</strong>}</p>
                    <details className="text-sm text-soft">
                      <summary className="inline-block cursor-pointer py-1">{day(f.at)}, seal {e.hash.slice(0, 8)}</summary>
                      <p className="pb-2 break-all">{e.body}</p>
                      <p className="pb-2 break-all">Seal: {e.hash}</p>
                    </details>
                  </div>
                </li>
              )
            })}
          </ol>
          {n > show && <button className="btn-quiet mt-4" onClick={() => setShow(show + PAGE)}>Show older entries</button>}
        </section>
      )}
    </div>
  )
}
