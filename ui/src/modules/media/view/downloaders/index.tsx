import type { PageOption } from '../../../../lib/modules/pages'
import type { Downloaders } from './shared'

/* ── Downloaders: qBittorrent, NZBGet, Shelfmark ──────────────────────── */

/**
 * A place on the switch for a client its own module's page draws (D19): the
 * page offers the same value and takes the place over. Never shown from here,
 * so a box without that module offers nothing for it.
 */
const placeOf = (value: string, label: string): PageOption<Downloaders> => ({
  value,
  label,
  shown: () => false,
})

// qBittorrent first: it is the one the *arrs reach for by default and the
// only one whose state changes minute to minute. Shelfmark is here rather
// than beside the shelf it fills — the manifest says why. The boards draw the
// switch from these (lib/modules/tabs.ts `withOptions`).
export const DOWNLOADER_OPTIONS: readonly PageOption<Downloaders>[] = [
  placeOf('qbt', 'qBittorrent'),
  placeOf('nzb', 'NZBGet'),
  placeOf('shelfmark', 'Shelfmark'),
]
