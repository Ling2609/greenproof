import { Link } from 'react-router-dom'
import { Title } from '../ui'

export default function Privacy() {
  return (
    <div className="page-narrow space-y-6">
      <Title>What is kept about you</Title>
      <h1>What is kept about you</h1>
      <section className="space-y-2">
        <h2>Your account</h2>
        <p>Your name, email and a scrambled form of your password. Organisers of groups you join see your name and email. There is one cookie, which keeps you signed in, and no tracking.</p>
      </section>
      <section className="space-y-2">
        <h2>Your photos</h2>
        <p>Proof you send is also kept on your own device until it has arrived, so a lost connection loses nothing. It stays there if you sign out before then. Pages you opened are also kept there so they work offline, until you sign out.</p>
        <p>The file you send is not kept. GreenProof saves a smaller copy without its location and camera details, the date the photo says it was taken, and a fingerprint of the file so you can prove later that the original is yours.</p>
        <p>Organisers can find every proof they checked, and see how much each member did in a drive, added up. If you take your name off a proof, it leaves your line in that list.</p>
        <p>Before approval, only the people on a proof and your group's organisers can see its photo. After approval, anyone you give the link to can, and chat apps show the photo and name under it. It shows on the group's public page only if you say so.</p>
      </section>
      <section className="space-y-2">
        <h2>Doing it together</h2>
        <p>Only you can add your name to someone else's proof. It then shows on that proof's page, and you can take it off at any time. The group's public page shows only how many others took part, not their names.</p>
      </section>
      <section className="space-y-2">
        <h2>The public record</h2>
        <p>When a proof is approved, the amount, date, group and drive go into the <Link className="link" to="/record">public record</Link> for good, with fingerprints of the photos and of each person's name. The name's fingerprint can't be turned back into your name.</p>
      </section>
      <section className="space-y-2">
        <h2>Deleting things</h2>
        <p>You can delete your photo and name from any proof on its page, or delete your whole account under <Link className="link" to="/account">Account</Link>. The photos, the name and what links them to the record are erased, and the approved amount stays in the group's total.</p>
      </section>
    </div>
  )
}
