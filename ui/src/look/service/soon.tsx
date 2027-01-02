import type { ReactNode } from 'react'
import { Two } from '../happened/bits'
import { Open, Part } from '../part'

// A service's first page before its words came: its own shape in open dots.

export const SoonLines = ({ n }: { n: number }) =>
  Array.from({ length: n }, (_, i) => (
    <li
      // biome-ignore lint/suspicious/noArrayIndexKey: lines without words yet.
      key={i}
      className="flex h-10 items-center justify-between border-line border-t max-rail:h-[46px]"
    >
      <Open w={90 + ((i * 37) % 50)} h={12} />
      <Open w={56} h={12} />
    </li>
  ))

const Soon = ({ title, n }: { title: string; n: number }) => (
  <Part title={title} place="service#soon">
    <ul className="m-0 mt-3 list-none p-0">
      <SoonLines n={n} />
    </ul>
  </Part>
)

/** `own` is what is known of its module's part. */
export const LookServiceSoon = ({ own }: { own: ReactNode }) => (
  <div aria-hidden="true">
    <Two
      beside={
        <>
          <Soon title="Now" n={5} />
          <Soon title="Who can open it" n={2} />
          <Soon title="Version" n={2} />
        </>
      }
    >
      <div className="@container/page empty:hidden">{own}</div>
      <Soon title="What happened" n={3} />
    </Two>
  </div>
)
