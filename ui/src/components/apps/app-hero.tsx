import type { AppStage } from '../../lib/stage'

/** Who can open an app, in words. */
export const WHO: Record<AppStage, string> = {
  live: 'Anyone can open it',
  lab: 'At home only',
  off: 'Nobody can open it',
}
