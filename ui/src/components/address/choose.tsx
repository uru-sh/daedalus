import { type FormEvent, useId, useState } from 'react'
import type { AddressApp, AddressPage } from '../../host/controller/generated'
import { post, type Refused } from '../../lib/browser-sign-in'
import { proven, useProof } from '../access/proof'
import { OutIcon } from '../out-icon'
import { Button } from '../ui/button'
import { Input } from '../ui/input'
import { Picker } from '../ui/picker'
import { useAction } from '../use-action'
import { ACTS, Before, CONNECTED, Forget, Say, Under, Why } from './parts'
import type { Has } from './use-addresses'
import { beforeYes, labelOf } from './words'

const SECOND = 'https://dash.cloudflare.com/profile/authentication'

/** The name, who can open it, what it means, and the yes of an owner who proves again who they are. */
export function Choose({
  its,
  page,
  load,
}: {
  its: AddressApp
  page: AddressPage
  load: Has['load']
}) {
  const id = useId()
  const proof = useProof({ className: 'w-64 max-w-full' })
  const { run, busy, error } = useAction()
  const { domains } = page.signIn
  // One that was begun goes on under its own name.
  const had = its.address === null ? null : its.address.address.replace('https://', '')
  const at = domains.find((d) => had?.endsWith(`.${d.name}`))
  const [label, setLabel] = useState(
    had !== null && at !== undefined ? had.slice(0, -at.name.length - 1) : labelOf(its.name),
  )
  const [chosen, setChosen] = useState(
    (at ?? domains.find((d) => d.answers) ?? domains[0])?.name ?? '',
  )
  const [sent, setSent] = useState<string | null>(null)
  const domain = domains.find((d) => d.name === chosen)
  const name = `${label}.${chosen}`
  const before = had ?? page.left.find((l) => l.app === its.app)?.name ?? null
  const taken = page.job?.taken === true && (sent === null || sent === name)
  if (domain === undefined)
    return (
      <>
        <Before page={page} load={load} />
        <Say>
          This account has no domain that Daedalus may use. Sign in again with the one that has it.
        </Say>
        <div className={ACTS}>
          <Forget load={load}>Sign out of this account</Forget>
        </div>
      </>
    )
  const show = (e: FormEvent) => {
    e.preventDefault()
    setSent(name)
    run(
      () =>
        proven(
          proof,
          (password) =>
            post('address/show', { app: its.app, label, domain: chosen, password }) as Promise<
              { ok: true } | Refused
            >,
        ),
      { invalidate: false, onDone: load },
    )
  }
  return (
    <form className="flex flex-col gap-6" onSubmit={show}>
      <Before page={page} load={load} />
      <Say>{CONNECTED}</Say>
      <div className="flex flex-col gap-2">
        <label htmlFor={id} className="text-state">
          Show <strong className="font-semibold">{its.name}</strong> at
        </label>
        <div className="flex max-w-[30rem] items-center gap-1.5">
          <Input
            id={id}
            value={label}
            className="min-w-0 flex-1"
            autoCapitalize="none"
            autoComplete="off"
            spellCheck={false}
            aria-invalid={taken || undefined}
            onChange={(e) => setLabel(e.target.value.toLowerCase().trim())}
          />
          <span aria-hidden="true">.</span>
          <Picker
            aria-label="Your domain"
            className="min-w-0 flex-1"
            value={chosen}
            onChange={setChosen}
            options={domains.map((d) => ({ value: d.name, label: d.name }))}
          />
        </div>
        {taken && <Why>{`${name} is used by something else. Choose another name.`}</Why>}
        {!domain.answers && (
          <Why>{`Cloudflare does not answer for ${chosen} yet, so a name there leads nowhere.`}</Why>
        )}
        <Say quiet>In the account {domain.account}.</Say>
        {before !== null && before !== name && (
          <Say quiet>
            It was {before} before. With another name it gets a new key, and every phone and browser
            needs it.
          </Say>
        )}
      </div>
      <Under title="Who can open it" place="Who can open it">
        <Say>
          <strong className="font-semibold">Only with my key.</strong> Strangers see a closed door.
        </Say>
      </Under>
      <Under title="Before you show it" place="Before you show it">
        <ul className="m-0 flex list-none flex-col gap-2 p-0">
          {beforeYes(its).map((line) => (
            <li key={line}>
              <Say>{line}</Say>
            </li>
          ))}
          {its.byPort && (
            <li>
              <Say>
                Whoever gets into your Cloudflare account could reach a little more of{' '}
                {its.computerName} than this app. Turn on its{' '}
                <a href={SECOND} target="_blank" rel="noreferrer">
                  second factor <OutIcon />
                </a>{' '}
                first.
              </Say>
            </li>
          )}
        </ul>
      </Under>
      {proof.field}
      <div className={ACTS}>
        <Button type="submit" disabled={busy || !proof.ready || label === '' || !domain.answers}>
          {busy ? 'One moment' : 'Show it'}
        </Button>
        <Forget load={load}>Not now</Forget>
      </div>
      <Why>{error}</Why>
    </form>
  )
}
