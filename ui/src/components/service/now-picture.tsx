import type { Owner, Scene } from '../../host/controller/generated'
import { usePlaying } from '../home/reads'

/** What goes on in it this minute, if anything does. */
export function useScene(owner: Owner | null): Scene | null {
  const { value } = usePlaying()
  if (owner === null) return null
  return value?.now.find((s) => s.owner?.kind === owner.kind && s.owner.id === owner.id) ?? null
}
