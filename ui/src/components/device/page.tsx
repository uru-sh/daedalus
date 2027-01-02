import type { ReactNode } from 'react'
import type { NodePolicy } from '../../host/node-policy'
import { client } from '../../lib/client'
import type { Computer } from '../../lib/client/computer'
import type { Phone } from '../../lib/client/phone'
import { cn } from '../../lib/cn'
import type { NodeClaudeData } from '../../lib/dashboard/node-claude'
import type { NodeSystemData } from '../../lib/dashboard/node-system'
import type { DevicePart, DeviceTab } from '../../lib/devices'
import { appleModel } from '../../lib/hardware/apple'
import { BETWEEN } from '../../look/computers/bits'
import {
  LookFrame,
  lightStanding as lookLight,
  lookStanding,
  TryAgain,
} from '../../look/computers/head'
import { LookOverview } from '../../look/computers/overview'
import { later } from '../later'
import type { At } from '../shell/open'
import { OwnHomeHere } from '../this-computer/home'
import { JoinForm } from '../this-computer/join'
import { LogTab } from '../this-computer/log'
import { Said } from '../this-computer/said'
import { type Here, useComputer } from '../this-computer/use-computer'
import { keepsHome, linkWords, phoneWords } from '../this-computer/words'
import { Button } from '../ui/button'
import { Nothing } from './kit'
import { factsOf, LightPage, systemOf } from './light'
import { OwnPhone, useThisPhone } from './own-phone'
import { Settings } from './settings'
import { Leave, OnlyHere, WhenWrong } from './settings-here'
import { ENDED, liveData, type Standing, specs, type View } from './view'
import { Parts, Subjects } from './waiting'

const Work = later(() => import('./work'), 'Work', <Subjects of={[4, 5]} />)
const Machine = later(() => import('./machine'), 'Machine', <Subjects of={[4, 5]} />)
const Setup = later(() => import('./setup'), 'Setup', <Subjects of={[5, 2, 3]} />)

// One device's page. The same parts whether the server says how it is or, on the device itself, its
// own service does: then it is read live, stands without the server, and has what only it can do.

const howItStands = lookStanding

type Shown = { tab: DeviceTab; part: DevicePart; askSantree: boolean }

/** The head every device has: its name, how it is, and what it looks like on its first page. */
type FrameProps = {
  at: At & { kind: 'device' }
  state: Standing | null
  facts?: string[]
  photo?: {
    form?: string | null
    model?: string | null
    hardware?: NodePolicy['hardware']
    asleep?: boolean
  }
  aside?: ReactNode
  children: ReactNode
}

export const Frame = ({ photo, facts: _, ...rest }: FrameProps) => (
  <LookFrame {...rest} {...(photo === undefined ? {} : { shape: photo })} />
)

const photoFrom = (d: NodeSystemData) => ({
  form: d.telemetry?.machine.form ?? null,
  model:
    d.telemetry?.machine.board_product ??
    d.telemetry?.machine.model ??
    d.node.device?.model ??
    null,
  hardware: d.node.policy.hardware,
  asleep: d.node.connected === false && !d.node.light,
})

/** A device seen from the server. */
export function FromServer({
  d,
  claude,
  tab,
  part,
  askSantree,
}: Shown & { d: NodeSystemData; claude: NodeClaudeData | null }) {
  const n = d.node
  const at = { kind: 'device' as const, id: n.id, name: n.name, os: n.os, tab }
  if (n.light) {
    const f = factsOf(d)
    return (
      <Frame
        at={at}
        state={lightStanding(d)}
        facts={[
          f?.model == null ? null : appleModel(f.model),
          f?.osVersion == null ? null : `${systemOf(n.os)} ${f.osVersion}`,
        ].filter((x): x is string => x != null)}
        photo={photoFrom(d)}
      >
        <LightPage d={d} tab={tab} />
      </Frame>
    )
  }
  const v: View = { d, here: null, claude, known: true }
  return (
    <Frame
      at={at}
      state={howItStands(v)}
      facts={specs(d.status, d.telemetry)}
      photo={photoFrom(d)}
      {...(d.node.away === 'no-answer' ? { aside: <TryAgain /> } : {})}
    >
      <Body v={v} tab={tab} part={part} askSantree={askSantree} />
    </Frame>
  )
}

function lightStanding({ node: n }: NodeSystemData): Standing {
  if (n.state !== 'approved') return ENDED
  return lookLight(n)
}

function Body({ v, tab, part, askSantree }: Shown & { v: View }) {
  switch (tab) {
    case 'work':
      return <Work v={v} />
    case 'machine':
      return (
        <>
          <Parts id={v.here === null ? v.d.node.id : null} os={v.d.node.os} part={part} />
          {part === 'setup' ? <Setup key={v.d.node.id} v={v} /> : <Machine v={v} part={part} />}
        </>
      )
    case 'settings':
      return <Settings key={v.d.node.id} v={v} askSantree={askSantree} />
    case 'log':
      return v.here === null ? null : <LogTab lines={v.here.log} />
    default:
      return <LookOverview v={v} />
  }
}

type OwnProps = Shown & {
  name: string
  os: string
  /** What the server says of it, once and while it answers. */
  server: NodeSystemData | null
  claude: NodeClaudeData | null
}

/** The device the app runs on. */
export function Own(props: OwnProps) {
  if (client.computer !== null) return <OwnComputer computer={client.computer} {...props} />
  if (client.phone !== null) return <OwnPhonePage phone={client.phone} {...props} />
  return null
}

function OwnComputer({ computer, ...rest }: OwnProps & { computer: Computer }) {
  const { here, said } = useComputer(computer)
  return (
    <>
      {here !== null && <Computers here={here} {...rest} />}
      <Said said={said} />
    </>
  )
}

function Computers({ here, name, os, server, claude, ...shown }: OwnProps & { here: Here }) {
  const { c } = here
  const d = liveData(here, server)
  const { tab } = shown
  const at = { kind: 'device' as const, id: null, name, os, tab }
  const link = linkWords(c)
  const letIn = keepsHome(c)
    ? tab === 'overview' && <OwnHomeHere here={here} />
    : c.device === null &&
      !c.controller &&
      tab === 'overview' && (
        <section className={cn('mb-10 max-w-[34rem]', BETWEEN)} data-place="device/let in">
          <h2 className="m-0 mb-1 text-detail">See your home here</h2>
          <p className="m-0 mb-4 text-ui text-muted-foreground">
            Until you sign in, this app shows only this computer. Sign in once, in the browser, and
            Home, Apps and your other phones and computers open here too.
          </p>
          <JoinForm here={here} />
        </section>
      )
  if (d === null)
    return (
      <Frame
        at={at}
        state={{ dot: 'bad', words: link.title, sub: link.sub }}
        aside={
          c.switchedOff ? (
            <Button onClick={() => here.ask({ do: 'open_login_items' })}>Open Login Items</Button>
          ) : undefined
        }
      >
        {letIn}
        {tab === 'log' ? (
          <LogTab lines={here.log} />
        ) : tab === 'settings' ? (
          <div className="max-w-[46rem]">
            <OnlyHere here={here} />
            <WhenWrong here={here} />
            <Leave here={here} />
          </div>
        ) : (
          <Nothing>
            This page waits for Daedalus on this computer. The log and the settings still work.
          </Nothing>
        )}
      </Frame>
    )
  const v: View = { d, here, claude, known: server !== null }
  // Its own state first; a connection that needs somebody says so instead.
  const state: Standing =
    link.tone === 'bad' || link.tone === 'warn'
      ? { dot: link.tone, words: link.title, ...(link.sub === '' ? {} : { sub: link.sub }) }
      : howItStands(v)
  return (
    <Frame at={at} state={state} facts={specs(d.status, d.telemetry)} photo={photoFrom(d)}>
      {letIn}
      <Body v={v} {...shown} />
    </Frame>
  )
}

function OwnPhonePage({ phone, name, os, tab, server }: OwnProps & { phone: Phone }) {
  const { p, link } = useThisPhone(phone)
  const at = { kind: 'device' as const, id: null, name, os, tab }
  const words = p === null ? null : phoneWords(p, link)
  return (
    <Frame
      at={at}
      state={
        words === null
          ? null
          : {
              dot:
                words.tone === 'ok' || words.tone === 'warn' || words.tone === 'bad'
                  ? words.tone
                  : 'off',
              words: words.title,
              sub: words.sub,
            }
      }
      facts={p === null ? [] : [appleModel(p.model), p.os]}
      aside={
        link.trouble === 'removed' ? (
          <Button onClick={() => void phone.unpair()}>Pair again</Button>
        ) : undefined
      }
    >
      {p !== null && <OwnPhone phone={phone} p={p} link={link} tab={tab} server={server} />}
    </Frame>
  )
}
