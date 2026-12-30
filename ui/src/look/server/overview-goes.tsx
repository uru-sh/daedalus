import {
  useBuilder,
  useGateway,
  useLastHour,
  useNetwork,
  useRuns,
} from '../../components/server/reads'
import { ofHome, page } from '../../components/server/to'
import { bytes, num } from '../../lib/format'
import { sum } from '../../lib/log-counts'
import { Open, Part } from '../part'
import { useVerdict, useWaiting } from '../reads'
import { type Going, Goings } from './bits'

/** Each of its other pages in one line: what is there now. */
export function GoesOn() {
  const { value: verdict, failed: noVerdict } = useVerdict()
  const { value: waiting, failed: noWaiting } = useWaiting()
  const hour = useLastHour()
  const { value: net, failed: noNet } = useNetwork()
  const { value: ai, failed: noAi } = useGateway()
  const { value: building, failed: noBuilding } = useBuilder()
  const { value: every, failed: noRuns } = useRuns()
  const concerns = verdict?.home.concerns ?? []
  const updates = waiting?.things.find((w) => w.kind === 'updates')
  const restart = waiting?.things.some((w) => w.kind === 'restart') === true
  const errors = hour.value === null ? null : sum(hour.value.levels.error)
  const loud = hour.value?.sources.filter((s) => s.errors > 0).length ?? 0
  const away = net?.hops.find((h) => h.up === false)
  const running = every?.runs.filter((r) => r.state === 'running' || r.state === 'working').length
  const broken = every?.runs.filter((r) => r.state === 'failed' || r.state === 'restarting').length
  const rows: Going[] = [
    {
      to: ofHome('health'),
      face: concerns.length === 0 ? 'check' : 'alerts',
      name: 'Health',
      what:
        verdict === null
          ? unread(noVerdict)
          : concerns.length === 0
            ? `${num(verdict.services.length)} apps watched`
            : concerns.map((c) => c.name).join(', '),
      value:
        verdict === null
          ? undefined
          : concerns.length === 0
            ? 'Fine'
            : `${num(concerns.length)} to look at`,
      bad: concerns.length > 0,
    },
    {
      to: page('system', 'updates'),
      face: 'updates',
      name: 'Updates',
      what:
        waiting === null
          ? unread(noWaiting)
          : (updates?.says.replace(/ and \d+ more$/, ' and more') ??
            'Everything is on its newest version'),
      value:
        updates?.count != null
          ? `${num(updates.count)} ready`
          : restart
            ? 'At the restart'
            : undefined,
    },
    {
      to: { to: '/logs' },
      face: 'logs',
      name: 'Logs',
      what:
        hour.value === null
          ? 'Every app'
          : loud === 0
            ? 'No errors'
            : `Errors from ${num(loud)} ${loud === 1 ? 'app' : 'apps'}`,
      value: errors === null ? undefined : `${num(errors)} in the last hour`,
    },
    {
      to: page('network', 'general'),
      face: 'net',
      name: 'Network',
      what:
        net === null
          ? unread(noNet)
          : net.wire.inDay === null
            ? 'The cable was not read lately'
            : `${bytes(net.wire.inDay)} received in a day`,
      value:
        net === null ? undefined : away === undefined ? 'Online' : `${away.label} does not answer`,
      bad: away !== undefined,
    },
    {
      to: page('ai', 'providers'),
      face: 'activity',
      name: 'Models',
      what: ai === null ? unread(noAi) : `${num(ai.callers.filter((c) => c.live).length)} ask it`,
      value: ai?.today == null ? undefined : `${num(ai.today.requests)} today`,
    },
    {
      to: ofHome('builds'),
      face: 'grid',
      name: 'Builds',
      what:
        building === null
          ? unread(noBuilding)
          : building.length === 0
            ? 'Nothing is building'
            : `${building.map((b) => b.app).join(', ')} ${building.length === 1 ? 'is' : 'are'} building`,
      value: building !== null && building.length > 0 ? 'Now' : undefined,
    },
    {
      to: ofHome('running'),
      face: 'settings',
      name: 'System',
      what: running === undefined ? unread(noRuns) : `${num(running)} running`,
      value:
        broken === undefined ? undefined : broken === 0 ? 'None failed' : `${num(broken)} failed`,
      bad: (broken ?? 0) > 0,
    },
  ]
  return (
    <Part title="What goes on" place="computers/home#In one line each">
      <Goings label="What goes on" rows={rows} />
    </Part>
  )
}
const unread = (failed: boolean) =>
  failed ? 'Could not be read now' : <Open w={112} h={10} className="my-1" />
