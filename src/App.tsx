import { useCallback, useEffect, useState } from 'react'
import { Link, NavLink, Route, Routes, useLocation, useNavigationType } from 'react-router-dom'
import { api, ApiError, type Me } from './api'
import { MeContext } from './me'
import { Offline } from './Offline'
import { Failed, SignedIn } from './ui'
import Home from './pages/Home'
import { Account, ConfirmEmails, Forgot, Join, Reset, SignIn, SignUp } from './pages/Account'
import { GroupPage, NewGroup } from './pages/Group'
import { DrivePage, EditDrive, NewDrive, Poster, SendProof } from './pages/Drive'
import Review from './pages/Review'
import ProofPage from './pages/Proof'
import JoinTeam from './pages/Team'
import RecordPage from './pages/Record'
import Summary from './pages/Summary'
import Privacy from './pages/Privacy'

const tab = ({ isActive }: { isActive: boolean }) =>
  `inline-flex min-h-11 items-center border-b-4 pt-1 font-bold ${isActive ? 'border-tag' : 'border-transparent hover:border-leaf-2'}`

export default function App() {
  const [me, setMe] = useState<Me | null | undefined>(undefined)
  const { pathname, key } = useLocation()
  const how = useNavigationType()
  const refresh = useCallback(() => api<Me | null>('/me').then(setMe, () => setMe((m) => m ?? null)), [])
  useEffect(() => {
    refresh()
  }, [refresh, pathname])
  useEffect(() => {
    // Coming back to an open tab brings the review count up to date.
    window.addEventListener('focus', refresh)
    return () => window.removeEventListener('focus', refresh)
  }, [refresh])
  useEffect(() => {
    const seen = () => sessionStorage.setItem('at ' + key, String(scrollY))
    addEventListener('scroll', seen, { passive: true })
    return () => removeEventListener('scroll', seen)
  }, [key])
  useEffect(() => {
    const y = how === 'POP' ? Number(sessionStorage.getItem('at ' + key)) : 0
    if (y) {
      // Going back: wait until the page is long enough again, but not for ever.
      const until = Date.now() + 2000
      const t = setInterval(() => {
        if (document.documentElement.scrollHeight - innerHeight >= y || Date.now() > until) {
          clearInterval(t)
          window.scrollTo(0, y)
        }
      }, 50)
      return () => clearInterval(t)
    }
    // Braces matter: newer browsers return a promise here, which React would take for a cleanup function.
    window.scrollTo(0, 0)
    // Only a new page moves the view, not a new address for the same one.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pathname])

  const organises = me?.groups.some((g) => g.role === 'organiser')
  const waiting = me?.groups.reduce((n, g) => n + g.waiting, 0) ?? 0
  return (
    <MeContext value={{ me, refresh }}>
      <a href="#main" className="sr-only focus:not-sr-only focus:absolute focus:z-10 focus:bg-tag focus:p-3">Skip to content</a>
      <div className="flex min-h-dvh flex-col">
        <header className="no-print bg-leaf text-white">
          <nav aria-label="Main" className="mx-auto flex max-w-5xl flex-wrap items-center gap-x-5 px-4 sm:gap-x-6 sm:px-6">
            <Link to="/" className="mr-auto inline-flex min-h-14 items-center gap-2 text-xl font-extrabold">
              <img src="/icon.svg" alt="" className="size-8" />
              <span className={`pt-1 ${organises ? 'max-sm:sr-only' : ''}`}>GreenProof</span>
            </Link>
            {me && (
              <>
                {organises && (
                  <NavLink to="/review" className={tab}>
                    Review{' '}
                    {waiting > 0 && (
                      <span className="ml-1 rounded-sm bg-tag px-1.5 pt-0.5 text-sm text-ink">
                        {waiting}<span className="sr-only"> waiting</span>
                      </span>
                    )}
                  </NavLink>
                )}
                <NavLink to="/" end className={tab}>My proof</NavLink>
                <NavLink to="/account" className={tab}>Account</NavLink>
              </>
            )}
            {me === null && <NavLink to="/signin" className={tab}>Sign in</NavLink>}
          </nav>
        </header>
        <Offline />
        <main id="main" className="grow">
          <Routes>
            <Route path="/" element={<Home />} />
            <Route path="/signin" element={<SignIn />} />
            <Route path="/signup" element={<SignUp />} />
            <Route path="/confirm" element={<ConfirmEmails />} />
            <Route path="/forgot" element={<Forgot />} />
            <Route path="/reset" element={<Reset />} />
            <Route path="/join/:code" element={<Join />} />
            <Route path="/account" element={<SignedIn><Account /></SignedIn>} />
            <Route path="/groups/new" element={<SignedIn><NewGroup /></SignedIn>} />
            <Route path="/g/:slug" element={<GroupPage />} />
            <Route path="/g/:slug/new-drive" element={<SignedIn><NewDrive /></SignedIn>} />
            <Route path="/d/:id" element={<DrivePage />} />
            <Route path="/d/:id/edit" element={<SignedIn><EditDrive /></SignedIn>} />
            <Route path="/d/:id/poster" element={<SignedIn><Poster /></SignedIn>} />
            <Route path="/d/:id/send" element={<SignedIn><SendProof /></SignedIn>} />
            <Route path="/summary" element={<SignedIn><Summary /></SignedIn>} />
            <Route path="/review" element={<SignedIn><Review /></SignedIn>} />
            <Route path="/p/:code" element={<ProofPage />} />
            <Route path="/p/:code/team" element={<SignedIn><JoinTeam /></SignedIn>} />
            <Route path="/record" element={<RecordPage />} />
            <Route path="/privacy" element={<Privacy />} />
            <Route path="*" element={<Failed error={new ApiError(404, '')} again={() => {}} />} />
          </Routes>
        </main>
        <footer className="no-print border-t-2 border-line">
          <div className="mx-auto flex max-w-5xl flex-wrap gap-x-6 px-4 py-4 text-sm sm:px-6">
            <Link className="link inline-flex min-h-11 items-center" to="/record">Public record</Link>
            <Link className="link inline-flex min-h-11 items-center" to="/privacy">What is kept about you</Link>
          </div>
        </footer>
      </div>
    </MeContext>
  )
}
