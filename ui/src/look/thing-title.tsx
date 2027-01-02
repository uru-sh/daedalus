import type { ReactNode } from 'react'
import { AppPicture, ComputerPicture } from './dots'

/**
 * The head of an app, a service or a computer, the same on each of its pages: its picture, its name,
 * how it is, and what can be done. What stands under it stays where it is from tab to tab.
 */
export function ThingTitle({
  face,
  name,
  line,
  wrong = null,
  aside,
}: {
  face: { app: string; whose?: 'own' } | { computer: Parameters<typeof ComputerPicture>[0]['kind'] }
  name: string
  line?: ReactNode
  /** Said only when it is not as it should be. */
  wrong?: ReactNode
  /** One gold button at most, the last. */
  aside?: ReactNode
}) {
  const picture = (size: 2 | 3) =>
    'app' in face ? (
      <AppPicture id={face.app} name={name} size={size} whose={face.whose} />
    ) : (
      <ComputerPicture kind={face.computer} size={size} />
    )
  return (
    <header className="mb-[30px] grid grid-cols-1 items-center gap-x-8 gap-y-[18px] max-rail:mb-6 @min-[62rem]/page:grid-cols-[minmax(0,1fr)_auto]">
      <div className="flex min-w-0 items-center gap-4 rail:gap-[22px]">
        <span className="flex-none self-start rail:hidden">{picture(2)}</span>
        <span className="flex-none self-start max-rail:hidden">{picture(3)}</span>
        <div className="min-w-0">
          <h1
            data-page-title
            className="m-0 -ml-[0.05em] min-w-0 text-balance text-title [overflow-wrap:anywhere]"
          >
            {name}
          </h1>
          <div className="mt-1.5 max-w-[44rem] text-pretty text-state wrap-anywhere empty:hidden">
            {line}
          </div>
          {wrong !== null && <p className="m-0 mt-1 text-state">{wrong}</p>}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2.5 empty:hidden has-[>span:only-child:empty]:hidden max-rail:[&>*]:flex-1 @min-[62rem]/page:justify-end">
        {aside}
      </div>
    </header>
  )
}
