// The picture of a service: its own mark from public/, found by the module's id.

import { folderOf } from './folders'
import { MODULE_SERVICES } from './services'

/** The files `public/icon-*` this build carries (vite.config.ts, vitest.config.ts). */
declare const __MARKS__: readonly string[]

/** Modules whose id is not the name of what they run. */
export const RUNS: Record<string, string> = {
  'app-db': 'postgres',
  pg: 'postgres',
  'claude-code': 'claude',
  cloudflared: 'cloudflare',
  intercept: 'mitmproxy',
  logging: 'loki',
  monitoring: 'grafana',
  'proton-bridge': 'proton-mail',
  calibre: 'calibre-web',
  downloads: 'qbittorrent',
  registry: 'zot',
  tv: 'jellyfin',
  'wg-easy': 'wireguard',
  'immich-redis': 'valkey',
  'matrix-linkedin': 'linkedin',
  'matrix-mcp-linkedin': 'linkedin',
  'matrix-whatsapp': 'whatsapp',
  'nextcloud-redis': 'redis',
  ...Object.fromEntries(MODULE_SERVICES.flatMap((s) => (s.mark ? [[s.module, s.mark]] : []))),
}

const FILES = new Map(
  __MARKS__.map((f) => [f.slice('icon-'.length).replace(/\.\w+$/, ''), `/${f}`]),
)

/** What a module runs: `tv` is Jellyfin. */
export const runs = (module: string): string => RUNS[module] ?? module

/** The mark of a module, null when it has none; `logo` is what its own page wears. */
export function markOf(module: string, logo?: string): string | null {
  // What only serves another program wears that program's mark; a door for Claude wears Claude's.
  const base = module.startsWith('mcp-') ? 'claude' : module.replace(/-(mcp|logs|pgvector)$/, '')
  const own = folderOf(base) === undefined ? undefined : `/icons/${base}`
  return own ?? FILES.get(RUNS[base] ?? base) ?? logo ?? null
}
