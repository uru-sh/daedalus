import { Blocks, type LucideIcon } from 'lucide-react'
import type { Owner } from '../../host/controller/generated'
import { called } from '../../lib/called'
import { num } from '../../lib/format'
import { type ModuleSwitch, structuralWhy } from '../../lib/module-switch'
import { MODULE_SERVICES } from '../../lib/services'
import { useShown } from '../../lib/shown'
import { Mark } from '../../look/mark'
import { LOOK } from '../../look/on'
import { setModuleEnabledFn } from '../../server/modules'
import { useCut } from '../cut'
import { Face, Row, Rows } from '../home/rows'
import { asksNow } from '../placed/asks'
import { useAddress } from '../server/addresses'
import { Asked } from '../service/settings'
import { ServiceSettingsButton } from '../service-settings'
import { Switch } from '../ui/switch'
import { useAction } from '../use-action'
import { Section } from '../viz'

/** The switches neither a job nor Add apps covers; `covered` is every id one of them draws. */
export function otherModules(rows: ModuleSwitch[], covered: ReadonlySet<string>): ModuleSwitch[] {
  return rows.filter((m) => !covered.has(m.id))
}

/** What an id alone does not say well. */
const NAMES: Record<string, string> = {
  n8n: 'n8n',
  ...Object.fromEntries(MODULE_SERVICES.map((s) => [s.module, s.name])),
}

/** A module as a name: its own, and for one that is only an id, the id as words. */
export function nameOf(id: string, owner: Owner | null): string {
  const known = NAMES[id]
  if (known !== undefined) return known
  if (owner !== null && owner.name !== id) return owner.name
  const s = id
    .replace(/-/g, ' ')
    .replace(/\bmcp\b/, 'for Claude')
    .replace(/\bvpn\b/, 'VPN')
  return s.charAt(0).toUpperCase() + s.slice(1)
}

/** A module's face: in the new look its picture, or the first letter of its name. */
export function ModuleFace({
  owner,
  id,
  name,
  icon,
  size = 32,
}: {
  owner: Owner | null
  id: string
  name: string
  icon: LucideIcon
  size?: number
}) {
  if (!LOOK || owner?.kind === 'app') return <Face owner={owner} icon={icon} size={size} />
  return <Mark id={owner?.kind === 'module' ? owner.id : id} name={name} size={32} />
}

/** Helpers and extras, each with its switch. */
export function Others({ rows }: { rows: ModuleSwitch[] }) {
  const { shown, more } = useCut(rows, 12)
  if (rows.length === 0) return null
  return (
    <Section title="Extras" aside={`${num(rows.filter((m) => m.running).length)} on`}>
      <div>
        <Rows label="Extras">
          {shown.map((m) => (
            <Other key={m.id} m={m} />
          ))}
        </Rows>
        {more}
        <p className="explain">
          A switch waits for Apply. Then what it runs stops and its page goes; what it kept stays.
        </p>
      </div>
    </Section>
  )
}

function Other({ m }: { m: ModuleSwitch }) {
  const who = useAddress()(m.id)
  const { run, busy, error } = useAction()
  const [on, show] = useShown(m.desired, busy, error !== null)
  const name = nameOf(m.id, who.owner)
  const at =
    m.hostnames.length > 0
      ? m.hostnames.join(', ')
      : m.containers.length === 0
        ? 'Runs nothing of its own'
        : m.containers.map(called).join(', ')
  const row = (
    <Row
      face={<ModuleFace owner={who.owner} id={m.id} name={name} icon={Blocks} />}
      name={name}
      what={at}
      {...(error !== null
        ? {
            more: (
              <span role="alert" className="text-danger-ink">
                {error}
              </span>
            ),
          }
        : m.desired !== m.running
          ? { more: m.desired ? 'On after Apply' : 'Off after Apply' }
          : {})}
      value={
        <>
          <ServiceSettingsButton ids={[m.id]} size="xs" />
          <Switch
            aria-label={`${name} on`}
            checked={on}
            disabled={busy}
            onCheckedChange={(v) => {
              show(v)
              run(() => setModuleEnabledFn({ data: { id: m.id, enabled: v } }))
            }}
          />
        </>
      }
    />
  )
  if (asksNow(m).length === 0) return row
  return (
    <>
      {row}
      <li className="pb-2.5 pl-[2.875rem]">
        <Asked m={m} />
      </li>
    </>
  )
}

/** What the server cannot do without, and why. */
export function CannotStop({ rows }: { rows: ModuleSwitch[] }) {
  const who = useAddress()
  const { shown, more } = useCut(rows, 8)
  if (rows.length === 0) return null
  return (
    <Section title="Cannot be turned off" aside={num(rows.length)}>
      <div>
        <Rows label="Cannot be turned off">
          {shown.map((m) => {
            const w = who(m.id)
            const why = structuralWhy(m)
            return (
              <Row
                key={m.id}
                face={
                  <ModuleFace
                    owner={w.owner}
                    id={m.id}
                    name={nameOf(m.id, w.owner)}
                    icon={Blocks}
                  />
                }
                name={nameOf(m.id, w.owner)}
                what={why.charAt(0).toUpperCase() + why.slice(1)}
                value={<ServiceSettingsButton ids={[m.id]} size="xs" />}
              />
            )
          })}
        </Rows>
        {more}
        <p className="explain">
          Daedalus needs these to work at all, or this home’s own files say they stay.
        </p>
      </div>
    </Section>
  )
}
