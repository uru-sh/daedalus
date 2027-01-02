import { Link } from '@tanstack/react-router'
import { type ReactNode, useState } from 'react'
import { isOwnHome } from '../../lib/operation'
import { Name } from '../../look/dots'
import { LOOK } from '../../look/on'
import { Unread } from '../../look/part'
import { PlaceHead } from '../place-head'
import { Button } from '../ui/button'
import { Choose } from './choose'
import { Begin, Left, Remove, Waiting } from './connect'
import { FirstHome, Making } from './moving'
import { Opened } from './opened'
import { ACTS, Before, Forget, Say } from './parts'
import { type Has, useAddresses } from './use-addresses'
import { screenOf } from './words'

/** An app's address on the internet: making it, its key, and taking it away. */
export function AddressOf({ app }: { app: string }) {
  const has = useAddresses()
  return (
    <AddressFrame app={app} has={has}>
      <Screens key={app} app={app} has={has} />
    </AddressFrame>
  )
}

const nameOf = ({ page }: Has, app: string) => page?.apps.find((a) => a.app === app)?.name ?? null

function AddressFrame({ app, has, children }: { app: string; has: Has; children: ReactNode }) {
  const name = nameOf(has, app)
  const title = name === null ? 'On the internet' : `${name} on the internet`
  const body = (
    <div className="flex max-w-[640px] flex-col gap-6" data-place="address#Address">
      {children}
    </div>
  )
  // A home that one computer keeps has no frame around its pages.
  if (!isOwnHome())
    return (
      <>
        <PlaceHead page="apps:apps" sub={title} />
        {body}
      </>
    )
  return (
    <main className="min-h-dvh bg-background pt-[calc(var(--page-top)+var(--inset-top))] pr-(--page-right) pb-16 pl-(--page-left) text-foreground">
      <div className="mx-auto max-w-[640px]">
        {LOOK && (
          <div className="mb-10">
            <Name />
          </div>
        )}
        <p className="m-0 mb-2 text-ui">
          <Link to="/start" className="text-muted-foreground">
            ‹ Home
          </Link>
        </p>
        <h1 data-page-title className="m-0 mb-7 text-balance text-title [overflow-wrap:anywhere]">
          {title}
        </h1>
        {body}
      </div>
    </main>
  )
}

export function Screens({ app, has }: { app: string; has: Has }) {
  const { page, load, failed } = has
  /** With a name still to take away, the person wants the app open again. */
  const [again, setAgain] = useState(false)
  if (page === null)
    return failed === null ? (
      <Say quiet>One moment</Say>
    ) : (
      <Unread again={() => void load()} why={failed} />
    )
  const screen = screenOf(page, app)
  const its = page.apps.find((a) => a.app === app)
  const with_ = { page, load }
  switch (screen.at) {
    case 'missing':
      return <Say>There is no app here that can have an address on the internet.</Say>
    case 'broken':
      return <Say>{screen.why}</Say>
    case 'busy':
      return <Say quiet>Another address is being changed. One moment.</Say>
    case 'making':
      return <Making job={screen.job} name={its?.name ?? app} />
    case 'copy':
      return <FirstHome names={screen.names} load={load} />
    case 'open':
      return <Opened its={screen.its} address={screen.address} {...with_} />
    case 'sign-in':
      return <Waiting to={screen.page} {...with_} />
    case 'choose':
      return <Choose its={screen.its} {...with_} />
    case 'begin':
      return <Begin its={screen.its} {...with_} />
    case 'left':
      return <Left names={screen.names} {...with_} />
    case 'remove':
      return again && its !== undefined ? (
        <Choose its={its} {...with_} />
      ) : (
        <Remove
          names={screen.names}
          onAgain={its?.cannot === null && its.runs ? () => setAgain(true) : null}
          {...with_}
        />
      )
    case 'cannot':
      return (
        <>
          <Before {...with_} />
          <Say>{screen.why}</Say>
          <div className={ACTS}>
            {page.signIn.is === 'in' ? (
              <Forget load={load}>Forget the sign-in</Forget>
            ) : (
              <Button variant="outline" onClick={() => void load()}>
                Look again
              </Button>
            )}
          </div>
        </>
      )
  }
}
