import { createFileRoute } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import {
  GateError,
  GateLinks,
  Off,
  PLAIN_LINK,
  useHost,
  useSession,
  Waiting,
} from '../components/access/frame'
import { TextField } from '../components/settings/parts'
import { Button } from '../components/ui/button'
import { useAction } from '../components/use-action'
import { homeOf, post } from '../lib/browser-sign-in'
import { askPasskey, TAKES_PASSKEYS } from '../lib/passkey'
import { GatePage } from '../look/access/gate'

// Signing in: a user name and a password the controller checks itself, with no identity provider in
// the way. Leaving is a full page load, since these pages have no router of the app's behind them.

export const Route = createFileRoute('/access/sign-in')({ component: SignInPage })

function SignInPage() {
  const [me] = useSession()
  const host = useHost()
  const [typed, setTyped] = useState(false)
  useEffect(() => {
    if (me?.state === 'signed-in') window.location.assign('/access')
  }, [me])
  // A home with no owner yet has nobody to sign in: its first page is the other one.
  useEffect(() => {
    if (me?.state === 'signed-out' && !me.ownerExists) window.location.replace('/access/setup')
  }, [me])

  return (
    <GatePage
      title="Sign in"
      lede={host === '' ? 'to your home' : `to ${host}`}
      place="frame/sign-in#Sign in"
    >
      {me === undefined || me.state === 'signed-in' ? (
        <Waiting />
      ) : me.state === 'off' ? (
        <Off reason={me.reason} />
      ) : (
        <>
          {TAKES_PASSKEYS && me.passkeys && <WithPasskey />}
          {(typed || !(TAKES_PASSKEYS && me.passkeys)) && (
            <SignInForm second={TAKES_PASSKEYS && me.passkeys} />
          )}
          <GateLinks>
            {!typed && TAKES_PASSKEYS && me.passkeys && (
              <button type="button" className={PLAIN_LINK} onClick={() => setTyped(true)}>
                Use my password
              </button>
            )}
            <a href="/access/recover">I lost my password or every phone and computer</a>
          </GateLinks>
        </>
      )}
    </GatePage>
  )
}

function WithPasskey() {
  const { run, busy, error } = useAction()
  return (
    <>
      <Button
        size="lg"
        className="self-start px-[22px] text-body"
        disabled={busy}
        onClick={() =>
          run(
            async () => {
              const passkey = await askPasskey()
              return typeof passkey === 'string' ? post('sign-in', { passkey }) : passkey
            },
            { invalidate: false, onDone: (v) => window.location.assign(homeOf(v)) },
          )
        }
      >
        {busy ? 'Signing in' : 'Use a passkey'}
      </Button>
      <GateError>{error}</GateError>
    </>
  )
}

function SignInForm({ second }: { second: boolean }) {
  const [username, setUsername] = useState('')
  const [password, setPassword] = useState('')
  const { run, busy, error } = useAction()
  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault()
        run(() => post('sign-in', { username, password }), {
          invalidate: false,
          onDone: (v) => {
            setPassword('')
            window.location.assign(homeOf(v))
          },
        })
      }}
    >
      <TextField
        label="User name"
        autoFocus={second}
        autoComplete="username"
        autoCapitalize="none"
        value={username}
        onValue={setUsername}
      />
      <TextField
        label="Password"
        type="password"
        autoComplete="current-password"
        value={password}
        onValue={setPassword}
      />
      <GateError>{error}</GateError>
      <Button
        type="submit"
        size="lg"
        variant={second ? 'outline' : 'default'}
        className="mt-2 w-full"
        disabled={busy || username === '' || password === ''}
      >
        {busy ? 'Signing in' : 'Sign in'}
      </Button>
    </form>
  )
}
