import { type FormEvent, useId, useState } from 'react'
import type { AddressApp, AddressLeft, AddressPage } from '../../host/controller/generated'
import { pasteFn, removeFn } from '../../server/address'
import { OutIcon } from '../out-icon'
import { Button } from '../ui/button'
import { Field, FieldLabel } from '../ui/field'
import { Input } from '../ui/input'
import { useAction } from '../use-action'
import { ACTS, Before, CONNECTED, Forget, Say, SignIn, Why } from './parts'
import type { Has } from './use-addresses'

const GET = 'https://developers.cloudflare.com/registrar/get-started/register-domain/'
const MOVE = 'https://developers.cloudflare.com/dns/zone-setups/full-setup/setup/'

/** What is needed first: a domain in a Cloudflare account. */
export function Begin({
  its,
  page,
  load,
}: {
  its: AddressApp
  page: AddressPage
  load: Has['load']
}) {
  const [moves, setMoves] = useState(false)
  const cut = its.address !== null
  return (
    <>
      <Before page={page} load={load} />
      {cut ? (
        <Say>
          {its.address?.problem ??
            `${its.address?.address.slice(8) ?? ''} is not finished, and it is closed. To go on, sign in with Cloudflare again.`}
        </Say>
      ) : (
        <Say>
          To reach {its.name} from anywhere you need a domain, a name like <code>example.com</code>,
          in a Cloudflare account.
        </Say>
      )}
      <div className={ACTS}>
        <SignIn load={load}>{cut ? 'Go on' : 'I have one there'}</SignIn>
        {!cut && (
          <>
            <Button asChild variant="outline">
              <a href={GET} target="_blank" rel="noreferrer">
                Get one <OutIcon />
              </a>
            </Button>
            <Button variant="outline" aria-expanded={moves} onClick={() => setMoves(!moves)}>
              Move mine there
            </Button>
          </>
        )}
      </div>
      {moves && (
        <div className="flex flex-col gap-2">
          <Say>
            Cloudflare then answers for your whole domain. If you get mail on it, check that its
            mail records came along before you change anything.
          </Say>
          <p className="m-0 text-ui">
            <a href={MOVE} target="_blank" rel="noreferrer">
              How to move it <OutIcon />
            </a>
          </p>
        </div>
      )}
    </>
  )
}

/** The page of Cloudflare is waited for. It comes back by itself to the computer that keeps the home. */
export function Waiting({
  to,
  page,
  load,
}: {
  to: string
  page: AddressPage
  load: Has['load']
}) {
  const id = useId()
  const [typed, setTyped] = useState('')
  const { run, busy, error } = useAction()
  const paste = (e: FormEvent) => {
    e.preventDefault()
    run(() => pasteFn({ data: { address: typed.trim() } }), {
      invalidate: false,
      onDone: () => {
        setTyped('')
        return load()
      },
    })
  }
  return (
    <>
      <Say>
        Cloudflare asks whether Daedalus may make tunnels and names in your account. Say yes there,
        and come back here.
      </Say>
      <div className={ACTS}>
        <Button asChild>
          <a href={to} target="_blank" rel="noreferrer">
            Sign in with Cloudflare <OutIcon className="text-inherit" />
          </a>
        </Button>
        <Forget load={load}>Not now</Forget>
      </div>
      <form className="mt-2 flex max-w-[30rem] flex-col gap-2.5" onSubmit={paste}>
        <Field>
          <FieldLabel htmlFor={id}>Did it end at a page that does not open?</FieldLabel>
          <Input
            id={id}
            value={typed}
            autoComplete="off"
            spellCheck={false}
            placeholder="http://127.0.0.1…"
            onChange={(e) => setTyped(e.target.value)}
          />
        </Field>
        <Say quiet>Copy the whole address of that page and paste it here.</Say>
        <div>
          <Button
            type="submit"
            size="sm"
            variant="outline"
            disabled={busy || typed.trim() === '' || undefined}
          >
            {busy ? 'One moment' : 'Use this address'}
          </Button>
        </div>
        <Why>{error ?? page.signIn.error}</Why>
      </form>
    </>
  )
}

const named = (names: AddressLeft[]) => names.map((l) => l.name).join(', ')

/** Closed here, and Cloudflare still has its name. */
export function Left({
  names,
  page,
  load,
}: {
  names: AddressLeft[]
  page: AddressPage
  load: Has['load']
}) {
  return (
    <>
      <Before page={page} load={load} />
      <Say>
        Closed. The name <code>{named(names)}</code> is still in Cloudflare. Sign in to remove it.
      </Say>
      <Say quiet>
        Its key goes with it. If you open it again, every phone and browser needs a new one.
      </Say>
      <div className={ACTS}>
        <SignIn load={load}>Sign in with Cloudflare</SignIn>
      </div>
    </>
  )
}

/** Signed in, with a name to take away. */
export function Remove({
  names: all,
  page,
  load,
  onAgain,
}: {
  names: AddressLeft[]
  page: AddressPage
  load: Has['load']
  /** The app can be opened again instead. */
  onAgain: (() => void) | null
}) {
  const { run, busy, error } = useAction()
  // One computer at a time: each has a tunnel of its own.
  const computer = all[0]?.computer ?? ''
  const names = all.filter((l) => l.computer === computer)
  return (
    <>
      <Before page={page} load={load} />
      <Say>{CONNECTED}</Say>
      <Say>
        <code>{named(names)}</code> goes from the account {names[0]?.account}, and its key with it.
        If you open it again, every phone and browser needs a new one.
      </Say>
      <div className={ACTS}>
        <Button
          disabled={busy}
          onClick={() =>
            run(() => removeFn({ data: { computer } }), { invalidate: false, onDone: load })
          }
        >
          {busy ? 'One moment' : 'Remove the name'}
        </Button>
        {onAgain !== null && (
          <Button variant="outline" disabled={busy} onClick={onAgain}>
            Open it again instead
          </Button>
        )}
        <Forget load={load}>Not now</Forget>
      </div>
      <Why>{error}</Why>
    </>
  )
}
