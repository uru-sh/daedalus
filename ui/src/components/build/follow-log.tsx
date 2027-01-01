import { useEffect, useRef } from 'react'
import { either } from '../../look/on'

// A build log that follows its own end while it grows, unless the reader has
// scrolled up — then it stays where they left it until they scroll back down.

const LOG_BOX = either(
  'm-0 max-h-[36rem] overflow-auto overscroll-contain rounded-xl bg-raised p-3 font-mono text-note whitespace-pre text-subdued',
  'm-0 max-h-[36rem] overflow-auto overscroll-contain border-line border-y py-3 font-mono text-[12.5px] leading-[18px] whitespace-pre text-foreground',
)

export function FollowLog({ text }: { text: string }) {
  const logRef = useRef<HTMLPreElement>(null)
  const follow = useRef(true)
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs when the text changes, by design.
  useEffect(() => {
    const el = logRef.current
    if (el !== null && follow.current) el.scrollTop = el.scrollHeight
  }, [text])

  return (
    <pre
      ref={logRef}
      className={LOG_BOX}
      onScroll={(e) => {
        const el = e.currentTarget
        follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40
      }}
    >
      {text}
    </pre>
  )
}
