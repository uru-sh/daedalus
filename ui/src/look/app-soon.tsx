import { FACT_ROW, SIDE, SIDES } from './app-facts'
import { Open, Part } from './part'

// A tab of an app that is still coming: its headings at once, open dots for what stands under them.

export const SoonPart = ({ title, h, rows = 0 }: { title: string; h?: number; rows?: number }) => (
  <Part title={title} place="app#soon">
    <div className="mt-3">
      {h !== undefined && <Open w="100%" h={h} />}
      <SoonRows n={rows} />
    </div>
  </Part>
)

const SoonRows = ({ n }: { n: number }) =>
  Array.from({ length: n }, (_, i) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: lines without words yet.
    <div key={i} className={FACT_ROW}>
      <Open w={90 + ((i * 37) % 50)} h={12} />
      <Open w={56} h={12} />
    </div>
  ))

const Numbers = ({ n }: { n: number }) => (
  <div className="flex flex-wrap gap-x-11 gap-y-6">
    {Array.from({ length: n }, (_, i) => (
      // biome-ignore lint/suspicious/noArrayIndexKey: numbers that are not here yet.
      <span key={i} className="flex flex-col gap-2.5">
        <Open w={84} h={30} />
        <Open w={104} h={12} />
      </span>
    ))}
  </div>
)

/** Numbers on top, lines without a heading, then the parts by name. */
export const TabSoon = ({
  numbers = 0,
  lines = 0,
  parts = [],
}: {
  numbers?: number
  lines?: number
  parts?: { title: string; h?: number; rows?: number }[]
}) => (
  <div aria-hidden="true" className="flex flex-col gap-11">
    {numbers > 0 && <Numbers n={numbers} />}
    {lines > 0 && (
      <div>
        <SoonRows n={lines} />
      </div>
    )}
    {parts.map((p) => (
      <SoonPart key={p.title} {...p} />
    ))}
  </div>
)

/** An app's first page before its words came. */
export const LookOverviewSoon = () => (
  <div className={SIDES} aria-hidden="true">
    <div className={SIDE}>
      <SoonPart title="What it uses" h={84} />
      <SoonPart title="How much it is asked" h={98} />
      <SoonPart title="What changed" rows={3} />
    </div>
    <div className={SIDE}>
      <SoonPart title="Now" rows={4} />
      <SoonPart title="Open in the last 30 days" h={24} />
      <SoonPart title="Who can open it" rows={3} />
    </div>
  </div>
)
