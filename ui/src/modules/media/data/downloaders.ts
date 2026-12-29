/**
 * The downloaders are one tab because they are one job.
 *
 * The torrent and usenet clients are fed by the same *arrs and land in the
 * same folder; a book fetcher fills the shelf. Each has its own version and its
 * own log, which is why they get options on one switch rather than a merged
 * list. Each is drawn by its module's page (D19), on the same switch, its slice
 * merged into this payload; what is left here is the tunnel they share.
 */
export type DownloadsData = {
  metricsState?: 'pending' | 'available' | 'unavailable' | 'disabled'
  metricsAsOf?: number
  /**
   * The tunnel every torrent and article goes through.
   *
   * Three facts, not a panel: the tunnel has a page of its own on Network ›
   * Going out, and the only part of it that belongs HERE is the part that
   * silently changes what this tab is reporting. A tunnel that is up but has
   * lost its forwarded port looks perfectly healthy and cannot seed.
   */
  vpn: {
    up: boolean | null
    country: string | null
    port: number | null
  }
}
