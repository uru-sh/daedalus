import type { NodePolicy } from '../../host/node-policy'
import type { Photo } from '../../lib/hardware/catalog'
import type { Parts } from '../../lib/hardware/parts'

// A device's picture: its photo when there is one, else a drawing of it, else its system's mark.

const PC = (os: string) => os === 'windows' || os === 'linux'

/** The photo of what the device says it is, or of the case chosen for it. */
export function photoOf(
  parts: Parts,
  os: string,
  model: string | null | undefined,
  hardware: NodePolicy['hardware'],
  name = '',
): Photo | null {
  const whole = parts.matching('machine', model, hardware?.finish)
  if (whole !== null) return whole.photo
  if (PC(os)) return parts.byId(hardware?.case)?.photo ?? null
  // A Mac older than its first report says nothing of itself: macOS names it after what it is.
  if (os === 'macos' && model == null && /macbook[- ]pro/i.test(name))
    return parts.matching('machine', 'Mac15,7', hardware?.finish)?.photo ?? null
  return null
}
