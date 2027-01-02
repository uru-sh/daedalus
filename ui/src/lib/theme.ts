/** Light, dark, or as the system has it. The colours themselves are look/tokens.css. */

const SCHEMES = ['light', 'dark', 'system'] as const
export type Scheme = (typeof SCHEMES)[number]

export function isScheme(v: unknown): v is Scheme {
  return typeof v === 'string' && (SCHEMES as readonly string[]).includes(v)
}

/** What the server keeps. `presetId` was a choice of colours: it goes back as it came. */
export type ThemeChoice = {
  presetId: string
  scheme: Scheme
}

export const DEFAULT_THEME: ThemeChoice = { presetId: 'terracotta', scheme: 'dark' }
