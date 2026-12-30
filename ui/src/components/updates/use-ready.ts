import { useRouter } from '@tanstack/react-router'
import { useEffect, useMemo, useState } from 'react'
import { called } from '../../lib/called'
import { ceremonyFor } from '../../lib/image-ceremony'
import { markOf } from '../../lib/marks'
import { allPages, type Page } from '../../lib/places'
import { errorText } from '../../lib/redact'
import { type QueueItem, withItem, withoutItem } from '../../lib/update-queue'
import { carried, type Pin, pinsOf } from '../../lib/updates'
import type { UpdatesData } from '../../modules/system/data/updates'
import {
  clearUpdateQueueFn,
  fetchImageUpdateStatus,
  queueUpdateFn,
  requestImageUpdateFn,
  unqueueUpdateFn,
} from '../../server/updates'
import { useWaiting } from '../home/reads'
import { usePolledStatus } from '../status'
import { useModules } from '../tab-status'
import { useTools } from '../tools/read'

// What the Updates page knows and does, apart from how it looks: what is ready, the queue the
// controller keeps, and the run that goes on.

/** All the ticked ones, for a no to the bar. */
const ALL = '*'

export function useReady(d: UpdatesData) {
  const router = useRouter()
  const modules = useModules()
  const pins = useMemo(() => pinsOf(d), [d])
  const [queue, setQueue] = useState<QueueItem[]>(d.queue)
  useEffect(() => setQueue(d.queue), [d.queue])
  const [picked, setPicked] = useState<string | null>(null)
  const [tags, setTags] = useState<Record<string, string>>({})
  // What this browser asked for, so its end is told here and an old one is not.
  const [asked, setAsked] = useState<QueueItem[] | null>(null)
  // Pressed in the bar of the ticked ones, so a no is said there.
  const [together, setTogether] = useState(false)

  const poll = usePolledStatus({
    initial: d.status,
    fetch: () => fetchImageUpdateStatus(),
    onSettle: (s) => {
      const done = asked !== null && asked.length > 0 && s.state === 'done'
      void (
        done ? clearUpdateQueueFn({ data: { completed: asked } }).then(setQueue) : Promise.resolve()
      )
        .catch(() => undefined)
        .then(() => router.invalidate())
    },
  })

  const withOther = carried(pins)
  const ready = pins.filter((p) => p.behind && !p.held && !withOther.has(p.row.container))
  const held = pins.filter((p) => p.behind && p.held)
  const engine = d.engine.verdict !== 'current' && d.engine.verdict !== 'unknown'
  const elsewhere = useElsewhere(new Set([...ready.map((p) => p.name), 'Daedalus']), modules)

  const nameOf = (container: string) =>
    pins.find((x) => x.row.container === container)?.name ?? container

  const item = (x: Pin, tag = tags[x.key] ?? null): QueueItem => {
    const now = x.row.tag ?? ''
    const to = tag ?? x.row.target
    const toTag = to === null || to === now ? null : to
    return {
      container: x.row.container,
      toTag,
      tag: now,
      lockstep: x.row.lockstep,
      ceremony: ceremonyFor({ ...x.row, tag: now }, toTag),
      typed: '',
    }
  }
  const isTicked = (x: Pin) => queue.some((q) => q.container === x.row.container)
  // It is shown at once; when the server says no, it is as it was, and the reason is told there.
  const [refused, setRefused] = useState<{ of: string; says: string } | null>(null)
  const ask = (
    of: string,
    change: (q: QueueItem[]) => QueueItem[],
    back: (q: QueueItem[]) => QueueItem[],
    answer: Promise<unknown>,
  ) => {
    setQueue(change)
    setRefused(null)
    answer.catch((e: unknown) => {
      setQueue(back)
      setRefused({ of, says: errorText(e) })
    })
  }
  /** One as it stood, whatever was ticked since. */
  const asWas = (container: string) => {
    const was = queue.find((q) => q.container === container)
    return (q: QueueItem[]) => (was === undefined ? withoutItem(q, container) : withItem(q, was))
  }
  const put = (it: QueueItem) =>
    ask(it.container, (q) => withItem(q, it), asWas(it.container), queueUpdateFn({ data: it }))
  const tick = (x: Pin) => {
    const { container } = x.row
    if (!isTicked(x)) return put(item(x))
    ask(
      container,
      (q) => withoutItem(q, container),
      asWas(container),
      unqueueUpdateFn({ data: { container } }),
    )
  }
  const choose = (x: Pin, tag: string) => {
    setTags((t) => ({ ...t, [x.key]: tag }))
    if (isTicked(x)) put(item(x, tag))
  }

  const run = (reviewed: QueueItem[], bar: boolean) => {
    setTogether(bar)
    setRefused(null)
    setAsked(reviewed)
    window.scrollTo({ top: 0 })
    poll.start(async () => {
      const r = await requestImageUpdateFn({ data: { targets: [], confirm: [], reviewed } })
      return r.ok ? { ok: true, value: r.id } : { ok: false, reason: r.reason }
    })
  }

  const running = poll.running || (asked !== null && poll.refusal === null)
  return {
    pins,
    ready,
    held,
    engine,
    elsewhere,
    queue,
    poll,
    running,
    asked,
    tags,
    together,
    nameOf,
    item,
    isTicked,
    tick,
    choose,
    run,
    /** Why the last press was refused: of one, or of the bar. */
    refusedOf: (container: string) => (refused?.of === container ? refused.says : null),
    barRefusal: refused?.of === ALL ? refused.says : together ? poll.refusal : null,
    clear: () =>
      ask(
        ALL,
        () => [],
        () => queue,
        clearUpdateQueueFn({ data: { completed: queue } }),
      ),
    /** The one that is open in the reader. */
    picked,
    /** Another one is opened, so the end of the last run is not told any more. */
    pick: (key: string | null) => {
      setPicked(key)
      setAsked(null)
    },
    close: () => setPicked(null),
  }
}
export type Ready = ReturnType<typeof useReady>

/** What waits for an update of its own kind: a tool, the version of a game. */
function useElsewhere(mine: ReadonlySet<string>, modules: ReturnType<typeof useModules>) {
  const names = useWaiting().value?.things.find((t) => t.kind === 'updates')?.names ?? []
  const pages = allPages(modules)
  const tools = useTools().value?.tools ?? []
  return names
    .filter((n) => !mine.has(called(n)))
    .map((name): { name: string; page: Page | undefined; icon: string | null } => {
      const tool = tools.find((t) => t.name === name)
      const id = tool?.id ?? name.toLowerCase().replace(/\s+/g, '-')
      return {
        name,
        icon: markOf(id),
        page: pages.find((x) =>
          tool === undefined
            ? x.label === name || x.key.endsWith(`/${id}`)
            : x.key === '/computers/tools',
        ),
      }
    })
    .filter((x) => x.page !== undefined)
}
