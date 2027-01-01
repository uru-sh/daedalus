import { Link } from '@tanstack/react-router'
import { Blocks } from 'lucide-react'
import { useState } from 'react'
import { called } from '../../lib/called'
import { num } from '../../lib/format'
import { type ModuleSwitch, structuralWhy } from '../../lib/module-switch'
import { providerOf, type SwitchPreview, switchPreview } from '../../lib/modules/infrastructure'
import type { Catalog, Need, Offers } from '../../lib/operation-types'
import { either, LOOK } from '../../look/on'
import { setModuleEnabledFn } from '../../server/modules'
import { AllLink, Face, Row, Rows } from '../home/rows'
import { PageState, SidePanel } from '../parts'
import { asksNow } from '../placed/asks'
import { useAddress } from '../server/addresses'
import { Asked } from '../service/settings'
import { ServiceSettingsButton } from '../service-settings'
import { EMPTY } from '../tokens'
import { Button } from '../ui/button'
import { useAction } from '../use-action'
import { startHere, useArmedKey, useOpener } from '../use-armed'
import { Dot, Facts, Section } from '../viz'
import { CannotStop, ModuleFace, nameOf, Others, otherModules } from './other-modules'

// Server › System › Who does what: each offer of the server's programs and the one that makes it. One
// that something cannot do without has no switch. Any other says first what stops with it and what would
// miss it; then the switch waits for Apply.

const OFFERS: Record<string, [name: string, does: string]> = {
  models: ['AI requests', 'Sends each one to its model'],
  database: ['Database', 'Keeps what your apps know'],
  deployment: ['Your own apps', 'Runs them, and puts new versions live'],
  dns: ['Names', 'Answers every name asked at home'],
  heartbeats: ['Timed jobs', 'Notices when one did not run'],
  door: ['The web door', 'Leads each address to its app'],
  'log-store': ['Reading logs', 'Finds the lines again'],
  logs: ['Logs', 'Keeps every line that was written'],
  metrics: ['Measuring', 'Keeps every figure'],
  files: ['Files of apps', 'Keeps what they are given'],
  'package-mirror': ['Packages', 'A copy of npm at home'],
  probes: ['Health', 'Asks every address if it answers'],
  publication: ['From the internet', 'Lets others in, to what you opened'],
  registry: ['Images', 'Keeps every app that was built'],
  'remote-access': ['Your VPN', 'Lets you in from anywhere'],
  'sign-in': ['Signing in', 'Knows who may come in'],
  'web-search': ['Web search', 'Looks things up for your models'],
  exit: ['Rented exits', 'What leaves under another address'],
}
const wordsOf = (offer: string): [string, string] => OFFERS[offer] ?? [offer.replace(/-/g, ' '), '']

export function Infrastructure({
  offers,
  switches,
  catalog,
}: {
  offers: Offers
  switches: ModuleSwitch[]
  /** What Add apps switches; null while the controller does not say. */
  catalog: Catalog | null
}) {
  const [open, setOpen] = useState<string | null>(null)
  const who = useAddress()
  const all = Object.keys(offers.offers).sort((a, b) => wordsOf(a)[0].localeCompare(wordsOf(b)[0]))
  const covered = new Set([...Object.keys(offers.modules), ...Object.keys(catalog?.entries ?? {})])
  const others = otherModules(switches, covered)
  const off = switches.filter((m) => !m.running && !others.includes(m))
  const undone = all.filter((j) => {
    const made = offers.offers[j]
    return made !== undefined && providerOf(made, offers.modules)?.provider.enabled !== true
  }).length
  const step = (by: 1 | -1) => setOpen((was) => all[all.indexOf(was ?? '') + by] ?? was)
  return (
    <>
      <PageState>
        <span className="inline-flex items-center gap-2">
          {!LOOK && <Dot state={undone > 0 ? 'off' : 'ok'} />}
          {undone > 0
            ? `${num(undone)} of ${num(all.length)} have nobody`
            : `All ${num(all.length)} have a program`}
        </span>
      </PageState>
      <div className={either('flex flex-col gap-11', 'flex flex-col gap-10')}>
        <Section title="One program for each">
          <Rows label="What your programs do for each other">
            {all.map((j) => (
              <Made
                key={j}
                offer={j}
                offers={offers}
                switches={switches}
                onOpen={() => setOpen(open === j ? null : j)}
              />
            ))}
          </Rows>
        </Section>
        <Others rows={others.filter((m) => !m.structural)} />
        <CannotStop rows={switches.filter((m) => m.structural && !(m.id in offers.modules))} />
        {off.length > 0 && (
          <Section title="Turned off" aside={<AllLink to={{ to: '/catalog' }}>Add apps</AllLink>}>
            <Rows label="Turned off">
              {off.map((m) => {
                const w = who(m.id)
                return (
                  <Row
                    key={m.id}
                    to={{ to: '/catalog' }}
                    face={
                      <Face
                        owner={w.owner ?? { kind: 'module', id: m.id, name: m.id }}
                        icon={Blocks}
                      />
                    }
                    name={nameOf(m.id, w.owner)}
                    what="Nothing of it runs. What it kept is still here"
                    value={m.desired ? 'On after Apply' : null}
                  />
                )
              })}
            </Rows>
          </Section>
        )}
      </div>
      {open !== null && (
        <OfferPanel
          key={open}
          offer={open}
          offers={offers}
          switches={switches}
          onClose={() => setOpen(null)}
          onStep={step}
        />
      )}
    </>
  )
}

type Of = { offer: string; offers: Offers; switches: ModuleSwitch[] }

function useOffer({ offer, offers, switches }: Of) {
  const made = offers.offers[offer]
  const found = made === undefined ? null : providerOf(made, offers.modules)
  const sw = switches.find((s) => s.id === found?.id)
  const running = sw?.running ?? found?.provider.enabled ?? false
  const desired = sw?.desired ?? running
  const needs = (
    made !== undefined && made.consumers.length > 0
      ? made.consumers
      : (found?.provider.dependents ?? [])
  ).filter((d) => d.enabled)
  const may = found !== null && sw !== undefined && !sw.structural && made?.required !== true
  return { found, sw, running, desired, needs, may, required: made?.required === true }
}

/** Many programs of one module: the picture is of the one that makes this offer. */
const markFor = (offer: string, id: string): string => (offer === 'exit' ? 'gluetun' : id)

function Made({ onOpen, ...of }: Of & { onOpen: () => void }) {
  const { found, running, desired, needs } = useOffer(of)
  const [name, does] = wordsOf(of.offer)
  return (
    <Row
      onClick={onOpen}
      face={
        <Face
          owner={
            found === null
              ? null
              : { kind: 'module', id: markFor(of.offer, found.id), name: found.provider.name }
          }
          icon={Blocks}
        />
      }
      name={name}
      what={found === null ? 'Nobody does it' : `${found.provider.name}. ${does}`}
      value={
        desired !== running
          ? desired
            ? 'On after Apply'
            : 'Off after Apply'
          : !running
            ? 'Off'
            : needs.length > 0
              ? `${num(needs.length)} ${needs.length === 1 ? 'needs' : 'need'} it`
              : null
      }
    />
  )
}

/** Long enough to read what stops with it. */
const QUESTION_MS = 60_000

function OfferPanel({
  onClose,
  onStep,
  ...of
}: Of & { onClose: () => void; onStep: (by: 1 | -1) => void }) {
  const j = useOffer(of)
  const [asked, ask, leave] = useArmedKey<boolean>(QUESTION_MS)
  const opener = useOpener(asked !== null, true)
  const { run, busy, error, clear } = useAction()
  const [name, does] = wordsOf(of.offer)
  const { found } = j
  const p = found === null || asked === null ? null : switchPreview(found.provider, asked)
  return (
    <SidePanel
      title={name}
      face={
        <Face
          size={40}
          owner={
            found === null
              ? null
              : { kind: 'module', id: markFor(of.offer, found.id), name: found.provider.name }
          }
          icon={Blocks}
        />
      }
      state={
        found === null
          ? 'Nobody does it'
          : `${found.provider.name}, ${j.running ? 'on' : 'off'}${j.desired === j.running ? '' : j.desired ? ', on after Apply' : ', off after Apply'}`
      }
      onClose={onClose}
      onStep={onStep}
      actions={
        found === null ? undefined : p !== null ? (
          <>
            <Button
              disabled={p.refused || busy}
              onClick={() =>
                run(async () => {
                  const r = await setModuleEnabledFn({
                    data: { id: found.id, enabled: asked === true },
                  })
                  if (r.ok) leave()
                  return r
                })
              }
            >
              {asked === true
                ? busy
                  ? 'Turning on'
                  : 'Turn on'
                : busy
                  ? 'Turning off'
                  : 'Turn off'}
            </Button>
            <Button
              ref={startHere}
              variant="outline"
              disabled={busy}
              onClick={() => {
                clear()
                leave()
              }}
            >
              Cancel
            </Button>
          </>
        ) : (
          <>
            {j.may && (
              <Button ref={opener} variant="outline" onClick={() => ask(!j.desired)}>
                {j.desired ? 'Turn off' : 'Turn on'}
              </Button>
            )}
            <ServiceSettingsButton ids={[found.id]} label="Its settings" />
          </>
        )
      }
    >
      {p !== null ? (
        <Before p={p} on={asked === true} />
      ) : (
        <>
          {does !== '' && <p className="m-0 text-muted-foreground">{does}.</p>}
          {j.sw !== undefined && asksNow(j.sw).length > 0 && <Asked m={j.sw} />}
          <Section title="What needs it" aside={num(j.needs.length)}>
            <Needs list={j.needs} />
          </Section>
          {found !== null && (
            <Section title="What it runs">
              <Facts
                list
                rows={[
                  {
                    k: 'Containers',
                    v: found.provider.impact.runs.map(called).join(', ') || 'None',
                  },
                  { k: 'Helpers', v: num(found.provider.impact.units.length) },
                ]}
              />
            </Section>
          )}
          {!j.may && found !== null && (
            <p className="m-0 text-muted-foreground text-ui">
              {j.sw?.structural === true
                ? `It cannot be turned off: ${structuralWhy(j.sw)}.`
                : 'It cannot be turned off while something needs it.'}
            </p>
          )}
        </>
      )}
      {error !== null && (
        <p role="alert" className="m-0 text-danger-ink text-ui">
          {error}
        </p>
      )}
    </SidePanel>
  )
}

function Needs({ list }: { list: Need[] }) {
  const who = useAddress()
  if (list.length === 0) return <p className={EMPTY}>Nothing now.</p>
  return (
    <ul className="m-0 list-none p-0">
      {list.map((d) => {
        const w = who(d.module)
        return (
          <li
            key={`${d.module}/${d.need}`}
            className="flex items-start gap-3 border-border border-b py-2.5 text-ui last:border-b-0"
          >
            <ModuleFace
              size={24}
              owner={w.owner}
              id={d.module}
              name={nameOf(d.module, w.owner)}
              icon={Blocks}
            />
            <span className="min-w-0">
              <span className="font-semibold">{nameOf(d.module, w.owner)}</span>
              <span className="text-muted-foreground">
                {d.missing === 'block' ? ' stops without it' : ' goes on without it'}
              </span>
              <span className="block text-muted-foreground text-note">{d.reason}</span>
            </span>
          </li>
        )
      })}
    </ul>
  )
}

/** What the switch takes, before it is asked for. */
function Before({ p, on }: { p: SwitchPreview; on: boolean }) {
  const names = (l: Need[]) => l.map((d) => d.module).join(', ')
  return (
    <>
      {p.blocking.length > 0 && (
        <p className="m-0 text-danger-ink">
          {`Not possible: ${names(p.blocking)} cannot go on without it. Turn those off first.`}
        </p>
      )}
      <Facts
        list
        rows={[
          { k: on ? 'Starts' : 'Stops', v: p.runs.map(called).join(', ') || 'No container' },
          { k: 'Helpers with it', v: p.units.length === 0 ? 'None' : num(p.units.length) },
          ...p.degrading.map((d) => ({ k: `${d.module} goes on`, v: d.reason })),
        ]}
      />
      {p.units.length > 0 && (
        <p className="m-0 font-mono text-muted-foreground text-note [overflow-wrap:anywhere]">
          {p.units.join(', ')}
        </p>
      )}
      <p className="m-0 text-muted-foreground text-ui">
        This is what it says of itself. What really stopped is told after Apply. What it keeps
        stays.{' '}
        {!on && (
          <>
            Turn it on again{' '}
            <Link to="/settings" search={{ tab: 'infrastructure' }}>
              here
            </Link>
            .
          </>
        )}
      </p>
    </>
  )
}
