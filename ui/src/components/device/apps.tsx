import { useState } from 'react'
import type { ContainerApp, Opens, PlacedApp } from '../../host/controller/generated'
import { bytes } from '../../lib/format'
import { AddressRow } from '../address/row'
import { type Has, useAddresses } from '../address/use-addresses'
import { filesRows } from '../files/its-files'
import { dayAt } from '../log/times'
import { OutIcon } from '../out-icon'
import { Choices } from '../placed/choices'
import { usePlaced } from '../placed/use-placed'
import { type Asked, AskFirst } from '../settings/ask-first'
import { Button } from '../ui/button'
import { Switch } from '../ui/switch'
import { WhatsNew } from '../whats-new'
import { AppsBeside, AppsLeft } from './files'
import { Code, Details, type LineRow, Lines, Nothing, Setting } from './kit'
import { PlacedHere } from './placed'
import { KeptData, RemoveApp } from './remove'
import type { View } from './view'

/** The apps this computer runs, each with who can open it and where; on the computer itself, also the
 * ones of the others that open here. From the home, also those a person put there. */
export function Apps({ v }: { v: View }) {
  const front = v.d.status?.front ?? null
  const containers = v.d.status?.containers ?? null
  const { here } = v
  const { placed, load } = usePlaced(here === null)
  // Said by the home; a computer alone does not know of Cloudflare.
  const has = useAddresses(here === null)
  const mine = placed.filter((p) => p.computer === v.d.node.id)
  const all = front?.apps ?? []
  const own = all.filter((a) => a.computer === null)
  const put = (id: string) => mine.find((p) => p.app === id && p.is === 'runs')
  const waiting = mine.filter((p) => put(p.app) === undefined || own.every((a) => a.id !== p.app))
  const others = here === null ? [] : all.filter((a) => a.computer !== null)
  // One with no page to open is an app all the same.
  const closed = (containers?.apps ?? []).filter((a) => !own.some((m) => m.id === a.id))
  return (
    <>
      {waiting.map((p) => (
        <PlacedHere key={p.app} p={p} libraries={filesOf(v, p.app)} has={has} onChanged={load} />
      ))}
      {own
        .filter((a) => waiting.every((p) => p.app !== a.id))
        .map((a) => (
          <App
            key={a.id}
            a={a}
            runs={containers?.apps.find((r) => r.id === a.id)}
            v={v}
            problem={here === null ? null : (front?.problem ?? null)}
            has={has}
            placed={put(a.id)}
            onChanged={load}
          />
        ))}
      {closed
        .filter((a) => waiting.every((p) => p.app !== a.id))
        .map((a) => (
          <Details key={a.id} title={a.name} place="device/work#App" note="App without a page">
            <Lines rows={versionOf(a, v)} />
            <Newer of={a} v={v} />
            {here !== null && <RemoveApp here={here} app={a} runs />}
          </Details>
        ))}
      {others.length > 0 && (
        <Details title="Apps on your other computers" place="device/work#Other apps">
          <Lines
            rows={others.map((a) => ({
              id: `${a.computer ?? ''}/${a.id}`,
              k: a.name,
              v: <Address of={a} />,
              sub: `On ${a.computer ?? ''}`,
            }))}
          />
        </Details>
      )}
      {(containers?.apps ?? []).length > 0 &&
        containers?.notes.map((n) => <Nothing key={n}>{n}</Nothing>)}
      {here !== null && <KeptData here={here} kept={containers?.kept ?? []} />}
      <AppsBeside v={v} />
      <AppsLeft v={v} />
    </>
  )
}

const bare = (address: string) => address.replace(/^http:\/\//, '')

function Address({ of: { address } }: { of: Opens }) {
  if (address === null) return <>Nowhere now</>
  return (
    <a href={address} target="_blank" rel="noreferrer">
      {bare(address)} <OutIcon />
    </a>
  )
}

/** What people brought to one of its apps. */
const filesOf = (v: View, app: string) =>
  (v.d.status?.containers?.libraries ?? []).filter((l) => l.app === app)

/** Where its files are, its version, and what it kept before an update while that is still here. */
const versionOf = (r: ContainerApp | undefined, v: View): LineRow[] => [
  ...(r === undefined
    ? []
    : filesRows(filesOf(v, r.id), v.here === null ? v.d.node.name : undefined)),
  ...(r?.version == null ? [] : [{ k: 'Version', v: r.version }]),
  ...(r?.copy == null
    ? []
    : [
        {
          k:
            r.copy.version === null
              ? 'Copy from before an update'
              : `Copy of version ${r.copy.version}`,
          v: `${bytes(r.copy.bytes)}, until ${dayAt(Date.parse(r.copy.until) / 1000)}`,
          sub: (
            <>
              To go back to it, in a terminal on that computer:{' '}
              <Code
                copy
              >{`sudo ${v.d.status?.agent ?? 'daedalus-agent'} containers undo ${r.id} with-copy`}</Code>{' '}
              The version it is of comes back too, and what was saved since then is lost.
            </>
          ),
        },
      ]),
]

/** The newer version that is tested: one press, on the computer itself. */
function Newer({ of, v: { d, here } }: { of: ContainerApp; v: View }) {
  const [asking, setAsking] = useState<Asked | null>(null)
  const { name, version, newer } = of
  const { doing, last } = d.status?.containers ?? {}
  const updating = doing === `Updating ${name}`
  const ended = last?.app === of.id && !last.ok && !updating ? last : null
  const go = () => here?.ask({ do: 'app_update', app: of.id })
  const press = () =>
    newer?.changes_data === true
      ? setAsking({
          title: `Update ${name} to ${newer.version}?`,
          detail: `The new version may change what ${name} has kept, so a copy is made first. It may take ${newer.copy === null ? 'as much as it keeps' : bytes(newer.copy)} of free disk, and the larger it is the longer. ${name} is closed until the new version answers. If the new version does not start, the one before comes back with everything as it was.${of.copy === null ? '' : ' The copy there is now is deleted once it runs.'}`,
          yes: 'Update',
          go,
        })
      : go()
  return (
    <>
      {newer != null && (
        <Setting
          name={
            newer.version === version
              ? 'A newer build is ready'
              : newer.waits === null
                ? `Version ${newer.version} is ready`
                : `Version ${newer.version} cannot come yet`
          }
          what={
            newer.waits ??
            (updating
              ? `Updating. ${newer.changes_data ? 'A copy of what it has kept is made first. ' : ''}It is closed until the new version answers.`
              : ended?.waits === true
                ? 'Waits for the internet. It tries again by itself.'
                : `${newer.version === version ? 'The same version, built again. ' : ''}It ran well in another home first.${here === null ? ' Updated in Daedalus on that computer.' : ''}`)
          }
          {...(ended === null || ended.waits ? {} : { wrong: ended.said })}
          below={newer.notes != null && <WhatsNew notes={newer.notes} className="mt-3" />}
        >
          {here !== null && newer.waits === null && (
            <Button
              size="sm"
              variant="outline"
              disabled={here.busy || !here.c.mayChange || doing != null}
              onClick={press}
            >
              Update
            </Button>
          )}
        </Setting>
      )}
      <AskFirst asked={asking} onClose={() => setAsking(null)} />
    </>
  )
}

function App({
  a,
  runs,
  v,
  problem,
  has,
  placed,
  onChanged,
}: {
  a: Opens
  runs: ContainerApp | undefined
  v: View
  problem: string | null
  has: Has
  /** A person put it there from the home. */
  placed: PlacedApp | undefined
  onChanged: () => unknown
}) {
  const [asking, setAsking] = useState<Asked | null>(null)
  const { here } = v
  const open = a.network === true
  const change = (on: boolean) => here?.ask({ do: 'app_network', app: a.id, on })
  return (
    <Details
      title={a.name}
      place="device/work#App"
      note="App"
      aside={
        a.address !== null && (
          <Button asChild size="sm" variant="outline">
            <a href={a.address} target="_blank" rel="noreferrer">
              Open <OutIcon />
            </a>
          </Button>
        )
      }
    >
      <Lines
        rows={[
          {
            k: 'Who can open it',
            v: open ? 'Anyone on your home network' : 'Only your computers and phones',
          },
          {
            k: 'Its address',
            v: <Address of={a} />,
            sub:
              problem ??
              runs?.stopped ??
              'In the browser of any computer with Daedalus, at home and away. On a phone, in the Daedalus app.',
          },
          ...(open
            ? [
                {
                  k: 'On your home network',
                  v:
                    a.network_address === null ? (
                      'No network now'
                    ) : (
                      <Code copy>{bare(a.network_address)}</Code>
                    ),
                },
              ]
            : []),
          ...versionOf(runs, v),
        ]}
      />
      <AddressRow has={has} app={a.id} name={a.name} />
      <Setting
        name="Also on my home network"
        what={
          here === null
            ? 'Changed in Daedalus on that computer.'
            : 'For a television, or anything else without Daedalus.'
        }
      >
        {here === null ? (
          <span className="text-ui text-muted-foreground">{open ? 'On' : 'Off'}</span>
        ) : (
          <Switch
            aria-label="Also on my home network"
            checked={open}
            disabled={here.busy || !here.c.mayChange}
            onCheckedChange={(on) =>
              on
                ? setAsking({
                    title: `Let anyone on your home network open ${a.name}?`,
                    detail:
                      'Everyone on your Wi-Fi can open it, guests too, without signing in to Daedalus.',
                    yes: 'Let them',
                    go: () => change(true),
                  })
                : change(false)
            }
          />
        )}
      </Setting>
      {runs !== undefined && <Newer of={runs} v={v} />}
      {placed !== undefined && (
        <Choices p={placed} libraries={filesOf(v, a.id)} onChanged={onChanged} />
      )}
      {here !== null && v.d.status?.containers != null && <RemoveApp here={here} app={a} runs />}
      <AskFirst asked={asking} onClose={() => setAsking(null)} />
    </Details>
  )
}
