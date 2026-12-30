import { Drawn } from '../graph'

// Who does what, in dots: from each job a line to the computer that answers it. The more it is asked,
// the wider; open dots lead to one that is asleep.

export type Wire = {
  /** Where it starts and ends, in pixels from the top. */
  from: number
  to: number
  awake: boolean
  /** 0 to 1 of the one asked most. */
  much: number
  /** Another one is looked at. */
  far: boolean
  /** This one is. */
  near: boolean
}

const ease = (t: number) => t * t * (3 - 2 * t)

export function Wires({ of, height }: { of: readonly Wire[]; height: number }) {
  return (
    <Drawn
      rows={Math.ceil(height / 2)}
      draw={(pen, w) => {
        for (const wire of of) {
          const wide = wire.awake ? 1 + Math.round(wire.much * 2) : 1
          let was: number | null = null
          let dot = 0
          for (let x = 0; x < w; x++) {
            const y = Math.round(
              (wire.from + (wire.to - wire.from) * ease(x / Math.max(1, w - 1))) / 2,
            )
            const top = Math.min(y, was ?? y) - Math.floor(wide / 2)
            const tall = Math.abs(y - (was ?? y)) + wide
            was = y
            for (let k = top; k < top + tall; k++) {
              const every = wire.awake ? (wire.far ? 3 : 1) : wire.far ? 0 : 3
              if (every > 0 && dot++ % every === 0)
                pen(wire.awake ? 'gold' : wire.near ? 'ink' : 'muted', x, k)
            }
          }
        }
      }}
    />
  )
}
