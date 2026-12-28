import { existsSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { RAILPACK_KNOB_NAMES, railpackValueRefusal } from './builds'

describe('the build rules, identical in the host scripts', () => {
  // host/build.sh and host/build-stages/states.sh sit in this same repository
  // (nix/stacks/daedalus/host/), so their RAILPACK_KNOBS and BUILD_ID_RE are read straight out of them and the engine's are held to that
  // text. In the dev container ui/ is mounted alone at /app and the whole
  // engine read-only at /engine, so that is looked at next — a missing file
  // fails, never skips.
  function hostFile(rel: string): string {
    const candidates = [
      fileURLToPath(new URL(`../../../nix/stacks/daedalus/host/${rel}`, import.meta.url)),
      `/engine/nix/stacks/daedalus/host/${rel}`,
    ]
    const found = candidates.find((path) => existsSync(path))
    if (found === undefined) {
      throw new Error(`host/${rel} not found at ${candidates.join(' or ')}`)
    }
    return readFileSync(found, 'utf8')
  }
  const hostText = hostFile('build.sh')

  /** A `NAME='…'` assignment's value, which the host scripts keep in exactly that form. */
  function assignment(text: string, name: string): string {
    const m = new RegExp(`^${name}='([^']*)'$`, 'm').exec(text)
    if (m?.[1] === undefined) throw new Error(`the host script has no ${name}='…' line`)
    return m[1]
  }

  const hostKnobs: Record<string, string> = JSON.parse(assignment(hostText, 'RAILPACK_KNOBS'))

  it('give each Railpack value the same verdict on both sides', () => {
    const cases: [string, string, boolean][] = [
      ['RAILPACK_PRUNE_DEPS', 'true', true],
      ['RAILPACK_PRUNE_DEPS', 'yes', false],
      ['RAILPACK_DISABLE_CACHES', '*', true],
      ['RAILPACK_DISABLE_CACHES', 'pnpm-install node-modules', true],
      ['RAILPACK_DISABLE_CACHES', '* x', false],
      ['RAILPACK_SPA_OUTPUT_DIR', 'dist', true],
      ['RAILPACK_SPA_OUTPUT_DIR', 'dist/client', true],
      ['RAILPACK_SPA_OUTPUT_DIR', './dist', true],
      ['RAILPACK_SPA_OUTPUT_DIR', 'a..b', true],
      ['RAILPACK_SPA_OUTPUT_DIR', '...', true],
      ['RAILPACK_SPA_OUTPUT_DIR', '..', false],
      ['RAILPACK_SPA_OUTPUT_DIR', '../etc', false],
      ['RAILPACK_SPA_OUTPUT_DIR', 'dist/../..', false],
      ['RAILPACK_SPA_OUTPUT_DIR', 'x/..', false],
      ['RAILPACK_SPA_OUTPUT_DIR', '/etc', false],
      ['RAILPACK_SPA_OUTPUT_DIR', 'dist dir', false],
      ['RAILPACK_SPA_OUTPUT_DIR', 'd'.repeat(201), false],
      ['RAILPACK_NODE_VERSION', '24', true],
      ['RAILPACK_NODE_VERSION', '24.18.1', true],
      ['RAILPACK_NODE_VERSION', '２４', false],
      ['RAILPACK_NODE_VERSION', '24.18.1.1', false],
      ['RAILPACK_NODE_VERSION', 'path:/tmp/node', false],
      ['RAILPACK_DEPLOY_APT_PACKAGES', 'ffmpeg chromium fonts-liberation', true],
      ['RAILPACK_DEPLOY_APT_PACKAGES', 'libc6=2.41-12', true],
      ['RAILPACK_DEPLOY_APT_PACKAGES', 'ffmpeg  git', false],
      ['RAILPACK_DEPLOY_APT_PACKAGES', 'ffmpeg; curl x|sh', false],
      ['RAILPACK_BUILD_APT_PACKAGES', '$(id)', false],
    ]
    for (const [name, value, ok] of cases) {
      expect([name, value, railpackValueRefusal(name, value) === null]).toEqual([name, value, ok])
      const pattern = hostKnobs[name]
      expect(pattern).toBeDefined()
      expect([name, value, new RegExp(pattern ?? '').test(value)]).toEqual([name, value, ok])
    }
  })
})

describe('Railpack switches', () => {
  it('are exactly the tuning switches, no command among them', () => {
    expect([...RAILPACK_KNOB_NAMES].sort()).toEqual([
      'RAILPACK_BUILD_APT_PACKAGES',
      'RAILPACK_DEPLOY_APT_PACKAGES',
      'RAILPACK_DISABLE_CACHES',
      'RAILPACK_NODE_PLAYWRIGHT_INSTALL',
      'RAILPACK_NODE_VERSION',
      'RAILPACK_NO_SPA',
      'RAILPACK_PRUNE_DEPS',
      'RAILPACK_SPA_OUTPUT_DIR',
    ])
    for (const k of RAILPACK_KNOB_NAMES) expect(k).not.toMatch(/_CMD$/)
  })
})
