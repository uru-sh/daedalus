// The front page: plain HTML, CSS and one small script, without the React and Tailwind of the other
// pages. Runs after their build and puts its page at the root of the same dist/client.
import { readFileSync } from 'node:fs'
import { defineConfig } from 'vite'
import names from '../agent/names/names.json' with { type: 'json' }
import { barSvg, dots, dotsSvg, NAME } from '../look/dots.ts'
import { drawnApps } from './src/data/drawn.ts'
import { SYSTEMS } from './src/data/systems.ts'
import { APP_STORE, NAME as PRODUCT, OG_ALT, REPO_URL, SITE_URL } from './src/names.ts'

const text = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8')
const icon = (name: string) => dotsSvg(text(`../look/icons/${name}.txt`))
// The marks of Apple, Windows and Linux (src/data/systems.ts). `false` shows our own three pictures instead.
const OWNERS_MARKS = true
const shape = (id: string, path: string) => {
  if (OWNERS_MARKS) return { path, size: 24 }
  const own = dots(text(`../look/icons/${id}.txt`))
  return { path: own.path, size: own.w }
}
const wide = OWNERS_MARKS ? 18 : 20
const mark = (id: string) =>
  `<svg class="mark" width="${wide}" height="${wide}" fill="currentColor" aria-hidden="true"><use href="#${id}-mark"/></svg>`
const dmg = `${REPO_URL}/releases/latest/download/${names.service}-macos.dmg`
const releases = `${REPO_URL}/releases/latest`
const systems = Object.entries(SYSTEMS)
// each mark once in the page, however often it is shown
const marks = `<svg width="0" height="0" class="marks">${systems
  .map(([id, system]) => {
    const { path, size } = shape(id, system.path)
    return `<symbol id="${id}-mark" viewBox="0 0 ${size} ${size}"><path d="${path}"/></symbol>`
  })
  .join('')}</svg>`
const tick =
  '<svg width="18" height="14" viewBox="0 0 9 7" shape-rendering="crispEdges" fill="currentColor" aria-hidden="true"><path d="M8 0h1v2h-1zM7 1h1v2h-1zM6 2h1v2h-1zM5 3h1v2h-1zM4 4h1v2h-1zM3 5h1v2h-1zM2 4h1v2h-1zM1 3h1v2h-1zM0 2h1v2h-1z"/></svg>'

const apps = drawnApps()
const app = (tag: string) => (a: { name: string; dots: string }) =>
  `<${tag}>${dotsSvg(a.dots, 2)}${a.name}</${tag}>`

const values: Record<string, string> = {
  site: SITE_URL,
  repo: REPO_URL,
  app: names.app,
  dmg,
  releases,
  guess: `${text('./landing/system.js').replace('export ', '')}document.documentElement.dataset.system = systemOf(navigator)`,
  downloads: systems
    .map(
      ([id, { name }]) =>
        `<a class="button for-${id}" data-words href="${id === 'mac' ? dmg : releases}">${mark(id)}Download for ${name}</a>`,
    )
    .join(''),
  systems: systems
    .map(
      ([id, { name }]) =>
        `<li><a class="in-${id}" href="${id === 'mac' ? dmg : releases}">${mark(id)}<b>${name}</b><small>${id === 'mac' ? 'Downloads now' : 'Opens GitHub'}</small>${tick}</a></li>`,
    )
    .join(''),
  phones: [
    {
      picture: 'iphone',
      name: 'iPhone app',
      state: APP_STORE ? 'in the App Store' : 'coming to the App Store',
      at: APP_STORE,
    },
    { picture: 'android', name: 'Android app', state: 'in the works', at: '' },
  ]
    .map(({ picture, name, state, at }) => {
      const inside = `${icon(picture)}<b>${name}</b><span>${state}</span>`
      return `<li data-words>${at ? `<a href="${at}">${inside}</a>` : `<div>${inside}</div>`}</li>`
    })
    .join(''),
  marks,
  ogAlt: OG_ALT,
  name: dotsSvg(NAME, 2, PRODUCT),
  apps: apps.slice(0, 16).map(app('li')).join(''),
  shelf: apps.slice(0, 6).map(app('span')).join(''),
}

export default defineConfig({
  root: new URL('./landing', import.meta.url).pathname,
  publicDir: false,
  build: {
    outDir: '../dist/client',
    emptyOutDir: false,
    assetsInlineLimit: 0,
    modulePreload: false,
  },
  plugins: [
    {
      name: 'fill',
      transformIndexHtml: {
        order: 'pre',
        handler: (html) =>
          html
            .replace(/\{icon:(\w+)\}/g, (_, name) => icon(name))
            .replace(/\{mark:(\w+)\}/g, (_, id) => mark(id))
            .replace(/\{bar:([\d.]+)(:off)?\}/g, (_, full, off) =>
              barSvg(Number(full), 140, Boolean(off)),
            )
            .replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole),
      },
    },
  ],
})
