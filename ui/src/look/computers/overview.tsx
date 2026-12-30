import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { NothingYet } from '../../components/device/allowed'
import { type LineRow, OpenRow } from '../../components/device/kit'
import { connectionRows, Traffic, WorkingNow } from '../../components/device/overview'
import { disksOf, type View } from '../../components/device/view'
import { deviceTo } from '../../components/shell/open'
import { Button } from '../../components/ui/button'
import type { Disk, Telemetry } from '../../host/controller/generated'
import { waitsForPress } from '../../lib/agent/updates'
import { cn } from '../../lib/cn'
import type { DevicePart, DeviceTab } from '../../lib/devices'
import { bytes, cpuName, duration, num, pct, rate, temp } from '../../lib/format'
import { timeOf } from '../../lib/home'
import { AppPicture } from '../dots'
import { Graph, Level } from '../graph'
import { amount } from '../home-computers'
import { All, LEADS, LINES, Part } from '../part'
import { Facts, NOTE, Quietly, ROWS } from './bits'
import { at, howIs, sixHours, usually, versionNote } from './facts'

// A computer's first page: what it does and how full it is at the left, the facts of it at the right.

type To = (tab: DeviceTab, part?: DevicePart) => ReturnType<typeof deviceTo>

export function LookOverview({ v }: { v: View }) {
  const { node: n, telemetry: t } = v.d
  const now = Date.now()
  const to: To = (tab, part) => deviceTo(v.here === null ? n.id : null, tab, part)
  const how = howIs(n, null, now)
  const on = v.here !== null || how.on
  return (
    <>
      <NothingYet v={v} />
      <div className="grid grid-cols-[minmax(0,1fr)_336px] gap-x-14 gap-y-10 max-[77.5rem]:grid-cols-[minmax(0,1fr)_288px] max-[77.5rem]:gap-x-10 max-[62.5rem]:grid-cols-1 max-rail:gap-y-[30px]">
        <div className="flex min-w-0 flex-col gap-10 max-rail:gap-[30px]">
          {how.bad && !on ? (
            <WhatItMayBe to={to} />
          ) : (
            !on &&
            t !== null && (
              <p className={cn(NOTE, 'm-0 block')}>
                <b className="block font-medium">
                  What it says below is from {at(Date.parse(t.sampled_at) / 1000, now)}.
                </b>
                <span className="text-muted-foreground">It is read again when it is back.</span>
              </p>
            )
          )}
          {on && <WorkingNow v={v} to={to} />}
          {t !== null && <Processor v={v} on={on} now={now} to={to} />}
          {t !== null && <Disks t={t} on={on} to={to} />}
          <Apps v={v} on={on} to={to} />
          <Models v={v} to={to} />
          <Traffic v={v} />
        </div>
        <div className="flex min-w-0 flex-col gap-9 max-[62.5rem]:grid max-[62.5rem]:grid-cols-2 max-[62.5rem]:gap-x-10 max-rail:flex! max-rail:gap-[30px]">
          {on && t !== null && <Now t={t} up={v.d.status?.os_uptime_secs ?? null} to={to} />}
          <Part title="Connection" place="device/overview#Connection">
            <Facts rows={connectionRows(v)} />
          </Part>
          <ItIs v={v} to={to} />
          <Version v={v} to={to} />
        </div>
      </div>
    </>
  )
}

function WhatItMayBe({ to }: { to: To }) {
  const causes: { id: string; name: string; what: string; act?: ReactNode }[] = [
    {
      id: 'power',
      name: 'It is closed or out of power',
      what: 'The most common. Open it, and it comes back within a minute.',
    },
    {
      id: 'internet',
      name: 'It is away from the internet',
      what: 'It answers again when it is back.',
    },
    {
      id: 'program',
      name: 'The app does not run on it',
      what: 'Open the app on it. It says what is wrong.',
    },
    {
      id: 'gone',
      name: 'It is no longer yours',
      what: 'Take away its access. It must be let in again to come back.',
      act: (
        <Button asChild size="sm" variant="outline">
          <Link {...to('settings')}>Take away</Link>
        </Button>
      ),
    },
  ]
  return (
    <Part title="What it may be" place="device/overview#What it may be">
      <ul className={LINES}>
        {causes.map((c) => (
          <li key={c.id} className="flex min-h-[52px] items-center gap-4 py-1.5 text-ui">
            <span className="min-w-0 flex-1">
              <b className="block font-medium">{c.name}</b>
              <span className="text-muted-foreground text-note">{c.what}</span>
            </span>
            {c.act}
          </li>
        ))}
      </ul>
    </Part>
  )
}

function Processor({ v, on, now, to }: { v: View; on: boolean; now: number; to: To }) {
  const { telemetry: t, cpuSpark, node } = v.d
  const threads = t?.cpu.threads ?? t?.cpu.cores ?? null
  const values = sixHours(cpuSpark, on)
  const said = usually(values, now, on)
  const start = now / 1000 - 6 * 3600
  return (
    <Part
      title="Processor"
      place="device/overview#Processor"
      aside={<All to={to('machine')}>Last 6 hours</All>}
    >
      {on && t?.cpu.usage_pct != null && (
        <div className="mt-2.5 flex flex-wrap items-baseline justify-between gap-x-6">
          <span className="text-muted-foreground text-ui">
            <b className="mr-1 font-light text-[32px] text-foreground leading-9 tracking-[-0.03em]">
              {pct(t.cpu.usage_pct)}
            </b>
            {threads !== null && `of ${num(threads)} threads`}
          </span>
          {said !== null && <span className="text-muted-foreground text-note">{said}</span>}
        </div>
      )}
      <div className="mt-3">
        <Graph
          values={values}
          rows={60}
          {...(cpuSpark.length === 0 ? { marks: [] } : {})}
          label={`The processor of ${node.name} in the last 6 hours`}
        />
      </div>
      <div
        aria-hidden="true"
        className="mt-1.5 flex justify-between text-axis text-muted-foreground"
      >
        {[0, 1, 2, 3, 4].map((i) => (
          <span key={i}>{timeOf(start + i * 5400)}</span>
        ))}
      </div>
      {(cpuSpark.length === 0 || !on) && (
        <p className="m-0 mt-3 text-muted-foreground text-note">
          {on
            ? 'Nothing was read yet.'
            : `Nothing after ${at(Date.parse(node.lastSeenAt) / 1000, now)}.`}
        </p>
      )}
    </Part>
  )
}

const usedOf = (d: Disk) =>
  d.total_bytes === null
    ? null
    : d.free_bytes !== null
      ? { used: d.total_bytes - d.free_bytes, total: d.total_bytes }
      : d.used_bytes !== null
        ? { used: d.used_bytes, total: d.total_bytes }
        : null

function Disks({ t, on, to }: { t: Telemetry; on: boolean; to: To }) {
  const disks = disksOf(t)
  if (disks.length === 0) return null
  return (
    <Part
      title={disks.length === 1 ? 'Disk' : 'Disks'}
      place="device/overview#Disks"
      aside={<All to={to('machine', 'storage')}>Details</All>}
    >
      <ul className={LINES}>
        {disks.map((d) => {
          const room = usedOf(d)
          const low = room !== null && room.used / room.total >= 0.9
          return (
            <li
              key={d.mount}
              className="grid min-h-11 grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)_minmax(104px,auto)] items-center gap-x-5 text-ui max-rail:grid-cols-[minmax(0,1fr)_auto] max-rail:gap-y-2 max-rail:py-3"
            >
              <span className="truncate">{d.name ?? d.mount}</span>
              <span className="min-w-0 max-rail:order-last max-rail:col-span-full">
                {room !== null && <Level full={room.used / room.total} off={!on} />}
              </span>
              <span className={cn('text-right', low ? 'text-bad' : 'text-muted-foreground')}>
                {room === null ? 'Not known' : low ? `${bytes(d.free_bytes)} left` : amount(room)}
              </span>
            </li>
          )
        })}
      </ul>
    </Part>
  )
}

/** Those it keeps running, as pictures; while it is away each says that it waits. */
function Apps({ v, on, to }: { v: View; on: boolean; to: To }) {
  const s = v.d.status
  const own = (s?.front?.apps ?? []).filter((a) => a.computer === null)
  const apps = [
    ...(s?.containers?.apps ?? []),
    ...own.filter((a) => s?.containers?.apps.every((c) => c.id !== a.id) !== false),
  ]
  if (apps.length === 0) return null
  return (
    <Part
      title="Apps on it"
      place="device/overview#Apps on it"
      aside={<All to={to('work')}>{`All ${String(apps.length)}`}</All>}
    >
      {on ? (
        <ul className="m-0 mt-4 flex list-none flex-wrap gap-x-[22px] gap-y-4 p-0">
          {apps.map((a) => (
            <li key={a.id}>
              <Link
                {...to('work')}
                title={a.name}
                aria-label={a.name}
                className="relative block text-foreground after:absolute after:-inset-1.5"
              >
                <AppPicture id={a.id} name={a.name} />
              </Link>
            </li>
          ))}
        </ul>
      ) : (
        <ul className={ROWS}>
          {apps.map((a) => (
            <OpenRow
              key={a.id}
              to={to('work')}
              face={<AppPicture id={a.id} name={a.name} />}
              name={a.name}
              side="Waits for this computer"
            />
          ))}
        </ul>
      )}
    </Part>
  )
}

function Models({ v, to }: { v: View; to: To }) {
  const rows = (v.d.providers ?? []).flatMap((p) => {
    const ready = new Set(p.loaded.map((m) => m.id))
    const kept = (p.models ?? []).filter((m) => m.downloaded && !ready.has(m.id))
    return [
      ...p.loaded.map((m) => ({ id: m.id, says: 'Ready now' })),
      ...kept.map((m) => ({
        id: m.id,
        says: m.size_gb === null ? '' : `${num(m.size_gb, 1)} GB`,
      })),
    ]
  })
  if (rows.length === 0) return null
  return (
    <Part
      title="AI models on it"
      place="device/overview#AI models on it"
      aside={<All to={to('work')}>{`All ${String(rows.length)}`}</All>}
    >
      <ul className={LINES}>
        {rows.slice(0, 6).map((m) => (
          <li key={m.id} className="flex min-h-11 items-center justify-between gap-5 text-ui">
            <Link {...to('work')} className={cn(LEADS, 'min-w-0 truncate hover:underline')}>
              {m.id}
            </Link>
            <span className="flex-none text-muted-foreground">{m.says}</span>
          </li>
        ))}
      </ul>
    </Part>
  )
}

function Now({ t, up, to }: { t: Telemetry; up: number | null; to: To }) {
  const { battery: b, memory: m } = t
  const down = t.network.reduce((n, x) => n + (x.rx_bps ?? 0), 0)
  const sent = t.network.reduce((n, x) => n + (x.tx_bps ?? 0), 0)
  const low = b?.percent != null && b.percent < 15 && b.charging !== true
  const rows: LineRow[] = [
    ...(t.cpu.temperature_c === null ? [] : [{ k: 'Temperature', v: temp(t.cpu.temperature_c) }]),
    ...(m.used_bytes === null || m.total_bytes === null
      ? []
      : [{ k: 'Memory', v: amount({ used: m.used_bytes, total: m.total_bytes }) }]),
    ...(b?.percent == null
      ? []
      : [
          {
            k: 'Battery',
            v: (
              <span className={cn(low && 'text-bad')}>
                {pct(b.percent, 0)}
                {b.charging === true && ', charging'}
              </span>
            ),
          },
        ]),
    ...(t.network.length === 0
      ? []
      : [
          { k: 'Down', v: rate(down) },
          { k: 'Up', v: rate(sent) },
        ]),
    ...(up === null ? [] : [{ k: 'On for', v: duration(up) }]),
  ]
  return (
    <Part
      title="Now"
      place="device/overview#Right now"
      aside={<All to={to('machine')}>Details</All>}
    >
      <Facts rows={rows} />
    </Part>
  )
}

function ItIs({ v, to }: { v: View; to: To }) {
  const { status: s, telemetry: t } = v.d
  if (s === null && t === null)
    return (
      <Part title="It is" place="device/overview#It is">
        <Quietly>It has said nothing of itself yet.</Quietly>
      </Part>
    )
  const chip = t?.machine.chip ?? t?.cpu.model ?? s?.cpu ?? null
  const memory = t?.memory.total_bytes ?? s?.memory_bytes ?? null
  const gpu = t?.gpus[0]
  return (
    <Part
      title="It is"
      place="device/overview#It is"
      aside={<All to={to('machine', 'hardware')}>Its parts</All>}
    >
      <Facts
        rows={[
          ...(s === null || s.os_name === ''
            ? []
            : [
                {
                  k: 'System',
                  v: `${s.os_name} ${s.os_version.replace(/ \(.*/, '')}`.trim(),
                },
              ]),
          ...(chip === null || chip === '' ? [] : [{ k: 'Processor', v: cpuName(chip) }]),
          ...(memory === null ? [] : [{ k: 'Memory', v: bytes(memory) }]),
          ...(gpu === undefined ? [] : [{ k: 'Graphics', v: gpu.name }]),
        ]}
      />
    </Part>
  )
}

function Version({ v, to }: { v: View; to: To }) {
  const s = v.d.status
  if (s === null) return null
  const note = versionNote(s)
  return (
    <Part
      title="Updates"
      place="device/overview#Updates"
      aside={<All to={to('settings')}>Change</All>}
    >
      <Facts
        rows={[
          { k: 'Updates itself', v: waitsForPress(s) ? 'No' : 'Yes' },
          ...(note === null || note === 'Updates when you ask' ? [] : [{ k: 'New', v: note }]),
        ]}
      />
    </Part>
  )
}
