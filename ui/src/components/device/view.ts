import type { StatusDocument, Telemetry } from '../../host/controller/generated'
import { called } from '../../lib/agent/updates'
import type { NodeClaudeData } from '../../lib/dashboard/node-claude'
import type { NodeSystemData } from '../../lib/dashboard/node-system'
import type { DevicePart, DeviceTab } from '../../lib/devices'
import { bytes, cpuName, since } from '../../lib/format'
import type { NodeRow } from '../../lib/repo/nodes'
import { either } from '../../look/on'
import type { Here } from '../this-computer/use-computer'
import type { DotState } from '../viz'

// What a computer's page is drawn from: the server's report of it, or, on the computer itself, what
// its own service says now with what only the server knows laid beside it.

export type View = {
  d: NodeSystemData
  /** The computer the app runs on: read live, and asked directly. */
  here: Here | null
  claude: NodeClaudeData | null
  /** The server answered about it, so what is kept there can be shown and changed. */
  known: boolean
}

/** This computer before the server has said anything of it. */
function rowOf(here: Here, s: StatusDocument): NodeRow {
  const { c } = here
  return {
    id: s.settings.node ?? '',
    publicKey: '',
    fingerprint: s.settings.fingerprint ?? '',
    state: 'approved',
    hostname: s.hostname,
    name: s.hostname,
    netName: s.hostname,
    namedByHousehold: false,
    os: c.platform,
    arch: s.arch,
    agentVersion: s.version,
    mac: null,
    lanIp: null,
    firstSeenAt: '',
    lastSeenAt: new Date().toISOString(),
    approvedAt: null,
    approvedBy: null,
    revokedAt: null,
    policy: {},
    policyChangedBy: null,
    policyChangedAt: null,
    connected: s.controller?.connected ?? false,
    claude: s.claude,
    lastSeenAgo: 0,
    light: false,
    device: null,
  }
}

/** The computer's own word first; the server's for what it alone reads. Null while its service is silent. */
export function liveData(here: Here, server: NodeSystemData | null): NodeSystemData | null {
  const d = here.c.dashboard
  if (d === null) return null
  return {
    node: {
      ...(server?.node ?? rowOf(here, d.status)),
      agentVersion: d.status.version,
      connected: d.status.controller?.connected ?? null,
    },
    status: d.status,
    telemetry: d.telemetry,
    providers: d.providers ?? [],
    releases: server?.releases ?? null,
    browserLatest: server?.browserLatest ?? null,
    macos: server?.macos ?? null,
    ios: null,
    accessories: [],
    cpuSpark: server?.cpuSpark ?? [],
    error: null,
  }
}

/** Under this it is a part of the system or a picture of a disk, not somewhere to keep things. */
const SMALL = 10e9
export const disksOf = (t: Telemetry) => t.disks.filter((x) => (x.total_bytes ?? 0) >= SMALL)

/** With less than this left nothing can be written: the agent's own line (node/checks). */
const FULL = 100e6

export type Standing = {
  dot: DotState
  words: string
  sub?: string
  /** Where its page shows what the words name. */
  at?: { tab: DeviceTab; part?: DevicePart }
}

/** Turned away: how it was last seen says nothing of how it is. */
export const ENDED: Standing = { dot: 'off', words: 'Its access has ended' }

const STORAGE = { tab: 'machine', part: 'storage' } as const

/** "Print Spooler and one more have stopped". */
export function stopped(services: readonly { name: string; display: string | null }[]): string {
  const first = services[0]?.display ?? services[0]?.name ?? 'A program'
  const more = services.length - 1
  if (more <= 0) return `${first} has stopped`
  return either(
    `${String(services.length)} programs have stopped`,
    `${first} and ${more === 1 ? 'one' : String(more)} more have stopped`,
  )
}

/** What its apps need: all of them, or one whose files are on a disk that is away. */
function appsStanding({ containers: c }: StatusDocument): Standing | null {
  if (c?.on !== true) return null
  const at = { tab: 'work' } as const
  if (c.problem !== null) {
    // Too little room, or an update that waits: those that run go on.
    const some = c.apps.some((a) => a.runs.some((r) => r.running))
    return some
      ? { dot: 'warn', words: 'Its apps need a look', sub: c.problem, at }
      : { dot: 'bad', words: 'Its apps do not run', sub: c.problem, at }
  }
  const away = c.libraries.find((l) => l.away && l.runs)
  return away === undefined
    ? null
    : {
        dot: 'warn',
        words: `${away.name} waits for its disk`,
        sub: 'The disk with its files is not connected. Connect it, and the app starts by itself.',
        at,
      }
}

/** How the computer is, in one sentence: the thing to act on first. */
export function standing({ d, here }: Pick<View, 'd' | 'here'>): Standing {
  const { node: n, status: s, telemetry: t } = d
  const it = here === null ? 'It' : 'This computer'
  if (n.state !== 'approved' && here === null) return ENDED
  if (n.connected === null && here === null)
    return { dot: 'off', words: 'Nobody can say how it is now' }
  if (s === null || (n.connected === false && here === null))
    return { dot: 'off', words: `Asleep or off, last seen ${since(n.lastSeenAgo)}` }
  const full = (t === null ? [] : disksOf(t)).find((x) => {
    const total = x.total_bytes
    return total !== null && total > 0 && x.free_bytes !== null && x.free_bytes / total < 0.1
  })
  const none = (t === null ? [] : disksOf(t)).find(
    (x) => x.free_bytes !== null && x.free_bytes < FULL,
  )
  if (none !== undefined)
    return {
      dot: 'bad',
      words: `${none.name ?? none.mount} is full`,
      sub: 'Make room on it, and everything goes on by itself.',
      at: STORAGE,
    }
  const apps = appsStanding(s)
  if (apps !== null) return apps
  if (s.hold_error !== null)
    return {
      dot: 'bad',
      words: `${it} cannot be kept awake`,
      sub: s.hold_error,
      at: { tab: 'settings' },
    }
  if (s.rolled_back !== null && s.update_ready === s.rolled_back.version)
    return {
      dot: 'warn',
      words: `The update to ${called(s.rolled_back.version, s)} did not start well`,
      at: { tab: 'settings' },
    }
  if (t !== null && t.services.length > 0)
    return { dot: 'bad', words: stopped(t.services), at: { tab: 'machine', part: 'health' } }
  if (full !== undefined)
    return {
      dot: 'warn',
      words: `${full.name ?? full.mount} has ${bytes(full.free_bytes)} left`,
      at: STORAGE,
    }
  if (s.restart_pending)
    return { dot: 'run', words: 'Daedalus is updating here', at: { tab: 'settings' } }
  if (t?.updates?.reboot_pending === true)
    return {
      dot: 'warn',
      words: 'A restart is needed to finish its updates',
      at: { tab: 'machine', part: 'software' },
    }
  if (here === null && s.allow?.switches?.some((x) => x.entry === 'state' && !x.on))
    return { dot: 'ok', words: 'It is connected', sub: 'It does not show how it is doing.' }
  const sub = s.old_name === undefined ? {} : { sub: s.old_name }
  return { dot: 'ok', words: `${it} is fine`, ...sub }
}

/** "Apple M3 Pro, 18 GB, macOS 26.2": what it is, in one line. */
export function specs(s: StatusDocument | null, t: Telemetry | null): string[] {
  const memory = t?.memory.total_bytes ?? s?.memory_bytes ?? null
  const chip = t?.machine.chip ?? t?.cpu.model ?? s?.cpu ?? null
  return [
    chip === null || chip === '' ? null : cpuName(chip),
    memory === null ? null : bytes(memory),
    s === null || s.os_name === ''
      ? null
      : `${s.os_name} ${s.os_version.replace(/ \(.*/, '')}`.trim(),
  ].filter((x): x is string => x !== null)
}
