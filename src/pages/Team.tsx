import { Link, Navigate, useNavigate, useParams } from 'react-router-dom'
import { api, day, num, useLoad } from '../api'
import { useMe } from '../me'
import { Failed, Form, Problem, Title, Wait } from '../ui'

type Team = { name: string | null; amount: number; unit: string; done_on: string; drive: string; open: boolean; on_it: boolean }

/** Where the link from a teammate leads. People add only themselves. */
export default function JoinTeam() {
  const { code = '' } = useParams()
  const { me } = useMe()
  const go = useNavigate()
  const { data: t, error, again } = useLoad<Team>(`/proofs/${encodeURIComponent(code)}/team`)
  if (error?.status === 403)
    return (
      <div className="page-narrow space-y-5">
        <Title>Add your name</Title>
        <h1>You're not in this group yet</h1>
        <Problem>{error.message}</Problem>
      </div>
    )
  if (error) return <Failed error={error} again={again} />
  if (!t) return <Wait />
  if (t.on_it) return <Navigate to={`/p/${code}`} replace />
  const what = `${num(t.amount)} ${t.unit}`
  if (!t.open)
    return (
      <div className="page-narrow space-y-5">
        <Title>Add your name</Title>
        <h1>It's too late to add your name</h1>
        <p>This proof of {what} has already been checked. Next time, open the link before an organiser gets to it.</p>
        <Link className="btn" to="/">My proof</Link>
      </div>
    )
  return (
    <div className="page-narrow">
      <Title>Add your name</Title>
      <h1>Did you do this together?</h1>
      <div className="sheet mt-6 space-y-4">
        <p className="text-lg"><strong>{what}</strong> for {t.drive}, on {day(t.done_on)}{t.name && <>, sent by {t.name}</>}.</p>
        <p>Add your name only if you were there. An organiser will see it when they check the photo. Once it's approved, everyone with the link sees your name as {me?.name}.</p>
        <Form button="I was there, add my name" busy="Adding…" onSend={async () => {
          await api(`/proofs/${code}/team`, 'POST', {})
          go(`/p/${code}`)
        }}>{null}</Form>
      </div>
    </div>
  )
}
