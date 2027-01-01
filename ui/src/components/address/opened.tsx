import { type ReactNode, useState } from 'react'
import type { AddressApp, AddressOpen, AddressPage } from '../../host/controller/generated'
import { post, type Refused } from '../../lib/browser-sign-in'
import { keyFn } from '../../server/address'
import { proven, useProof } from '../access/proof'
import { Copy } from '../copy'
import { OutIcon } from '../out-icon'
import { SureButton } from '../sure-button'
import { Button } from '../ui/button'
import { useAction } from '../use-action'
import { CloseIt, CloseSaid, LastVisit, useClose } from './close'
import { ACTS, Say, Under, Why } from './parts'
import type { Has } from './use-addresses'
import { filled, internetOf } from './words'

/** An app that is open to the internet: where, its key for a phone or a browser, a new one, and the end of it. */
export function Opened({
  its,
  address: a,
  page,
  load,
}: {
  its: AddressApp
  address: AddressOpen
  page: AddressPage
  load: Has['load']
}) {
  const close = useClose(its.app, load)
  const [key, setKey] = useState<string | null>(null)
  const job = page.job?.app === its.app ? page.job.error : null
  return (
    <>
      <div className="flex flex-col gap-1.5">
        <p className="m-0 text-state [overflow-wrap:anywhere]">
          {a.problem === null && job === null ? `${its.name} answers at ` : 'Its address is '}
          <a href={a.address} target="_blank" rel="noreferrer">
            {a.address} <OutIcon />
          </a>
        </p>
        <Say quiet>{page.inClear}</Say>
        <Say quiet>
          Open to the internet · only with a key · <LastVisit at={a.last} />
        </Say>
        <Why>{a.problem ?? job}</Why>
      </div>
      <div className={ACTS}>
        {key === null && <ShowKey app={its.app} onKey={setKey} />}
        <CloseIt close={close} size="default" />
      </div>
      <CloseSaid close={close} />
      {key !== null && <Phones its={its} address={a.address} page={page} value={key} />}
      <NewKey app={its.app} onKey={setKey} />
    </>
  )
}

function ShowKey({ app, onKey }: { app: string; onKey: (key: string) => void }) {
  const { run, busy, error } = useAction()
  return (
    <>
      <Button
        disabled={busy}
        onClick={() =>
          run(() => keyFn({ data: { app } }), {
            invalidate: false,
            onDone: (did) => onKey(did.key),
          })
        }
      >
        {busy ? 'One moment' : 'Set up a phone or browser'}
      </Button>
      <Why>{error}</Why>
    </>
  )
}

/** What is typed once on each phone and in each browser. The key itself is never drawn. */
export function Phones({
  its,
  address,
  page,
  value: key,
}: {
  its: AddressApp
  address: string
  page: AddressPage
  value: string
}) {
  const { phone } = internetOf(its.app)
  const has = { header: page.header, key, home: its.atHome, away: address }
  return (
    <>
      {phone.length > 0 && (
        <Under title="On your phone" place="On your phone">
          <ol className="m-0 flex list-none flex-col gap-5 p-0">
            {phone.map(({ says, values }, i) => (
              <li key={says} className="flex gap-3">
                <span className="flex-none text-muted-foreground tabular-nums">{i + 1}.</span>
                <div className="min-w-0 flex-1">
                  <Say>{says}</Say>
                  {values.map((v) => (
                    <Value
                      key={v.name}
                      name={v.name}
                      text={filled(v.value, has)}
                      hidden={v.value === '{key}'}
                    >
                      {`Not open there yet. On ${its.computerName}, turn on “Also on my home network” for it.`}
                    </Value>
                  ))}
                </div>
              </li>
            ))}
          </ol>
        </Under>
      )}
      <Under title="In a browser" place="In a browser">
        <div>
          <Say>Open the address and type its key. That browser remembers it for 30 days.</Say>
          <Value name="Address" text={address} />
          <Value name="Key" text={key} hidden />
        </div>
      </Under>
    </>
  )
}

function Value({
  name,
  text,
  hidden = false,
  children,
}: {
  name: string
  text: string | null
  /** A secret: it can be copied, and is not shown. */
  hidden?: boolean
  /** In its place, while there is none. */
  children?: ReactNode
}) {
  return (
    <div className="mt-1.5 flex min-h-9 items-center gap-3 text-ui">
      <span className="w-16 flex-none text-muted-foreground">{name}</span>
      {text === null ? (
        <span className="min-w-0 flex-1">{children}</span>
      ) : (
        <>
          <code className="min-w-0 [overflow-wrap:anywhere]">{hidden ? '••••••••' : text}</code>
          <Copy text={text} {...(hidden ? { name: name.toLowerCase() } : {})} />
        </>
      )}
    </div>
  )
}

function NewKey({ app, onKey }: { app: string; onKey: (key: string) => void }) {
  const proof = useProof({ className: 'w-64 max-w-full' })
  const { run, busy, error, notice } = useAction()
  const make = () =>
    run(
      () =>
        proven(
          proof,
          (password) =>
            post('address/key', { app, password }) as Promise<{ ok: true; key: string } | Refused>,
        ),
      {
        invalidate: false,
        onDone: (did) => onKey(did.key),
        notice: 'It has a new key. The old one opens nothing any more.',
      },
    )
  return (
    <Under title="Lost a phone?" place="New key">
      <Say>Make a new key. Every phone and browser needs the new one.</Say>
      {proof.field}
      <div className={ACTS}>
        <SureButton
          label="Make a new key"
          working="Making it"
          size="default"
          variant="outline"
          busy={busy}
          disabled={!proof.ready}
          ask="Every phone and browser that has the old one is shut out until you give it the new one."
          onSure={make}
        />
      </div>
      {notice !== null && (
        <p role="status" className="m-0 text-ui">
          {notice}
        </p>
      )}
      <Why>{error}</Why>
    </Under>
  )
}
