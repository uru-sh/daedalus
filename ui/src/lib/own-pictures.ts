// The pictures in dots a home brings itself, by the app: from an app's own folder, or from the site for
// an app that has none (agent/src/controller/pictures.rs). They come with the first answer.

export type OwnPicture = { big?: string; small?: string }

let all: ReadonlyMap<string, OwnPicture> = new Map()

const square = (v: unknown, size: number): v is string => {
  if (typeof v !== 'string') return false
  const rows = v.trimEnd().split('\n')
  return rows.length === size && rows.every((r) => r.length === size && /^[#.]+$/.test(r))
}

export function keepPictures(said: unknown): void {
  const given = typeof said === 'object' && said !== null ? Object.entries(said) : []
  all = new Map(
    given.map(([id, v]: [string, unknown]) => {
      const { big, small } = (v ?? {}) as Record<string, unknown>
      return [id, { ...(square(big, 32) && { big }), ...(square(small, 20) && { small }) }]
    }),
  )
}

/** Its picture. One that is known without any is the home's own app too: it has its letter. */
export const ownPicture = (id: string): OwnPicture | undefined => all.get(id)
