import { Link } from '@tanstack/react-router'
import { useModules } from '../../components/tab-status'
import { Button } from '../../components/ui/button'
import type { Verdict } from '../../host/controller/generated'
import { concernTo } from '../../lib/home'
import { FaceOf } from '../face'
import { LINES } from '../part'

/** What needs someone: each with why, and the one page to go to. */
export function Concerns({
  verdict,
  gold = false,
}: {
  verdict: Verdict
  /** The first of them is the one thing to do on its page. */
  gold?: boolean
}) {
  const modules = useModules()
  return (
    <ul className={LINES}>
      {verdict.home.concerns.map((c, i) => {
        const { to, place, label } = concernTo(c, verdict, modules)
        return (
          <li
            key={`${c.kind} ${c.name}`}
            data-problem={c.status}
            className="grid min-h-[72px] grid-cols-[32px_minmax(0,1fr)_auto] items-center gap-x-[18px] py-2.5 max-rail:grid-cols-[32px_minmax(0,1fr)] max-rail:gap-y-3 max-rail:py-3.5"
          >
            <FaceOf concern={c} />
            <span className="min-w-0">
              <b className="block font-medium text-[15px] leading-5 [overflow-wrap:anywhere]">
                {c.name}
              </b>
              <span className="block text-muted-foreground text-ui [overflow-wrap:anywhere]">
                {c.says}
              </span>
            </span>
            <Button
              asChild
              variant={gold && i === 0 ? 'default' : 'outline'}
              className="max-rail:col-start-2 max-rail:justify-self-start"
            >
              <Link {...to}>
                {place === 'computers' && label === 'See Overview' ? 'See the computer' : label}
              </Link>
            </Button>
          </li>
        )
      })}
    </ul>
  )
}
