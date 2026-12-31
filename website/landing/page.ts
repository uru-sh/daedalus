// The pictures of the front page. Without this script, or without WebGL 2, the page has a still one.
import { type Look, Scene } from '../../look/scene/scene.ts'
import { words } from '../../look/scene/hour.ts'

const dark = matchMedia('(prefers-color-scheme: dark)')
const phone = matchMedia('(max-width: 700px)')
const hour = () => (dark.matches ? 'night' : 'day')
const all = (selector: string) => [...document.querySelectorAll(selector)]

function scene(parent: Element | null, look: () => Look, failed?: () => void) {
  if (!parent) return
  const canvas = document.createElement('canvas')
  canvas.setAttribute('aria-hidden', 'true')
  parent.append(canvas)
  const drawn = new Scene(canvas, look(), { failed })
  const again = () => drawn.set(look())
  dark.addEventListener('change', again)
  phone.addEventListener('change', again)
  // the words take their final place with the font
  void document.fonts.ready.then(again)
  return canvas
}

const top = document.getElementById('scene')
const hero = scene(
  top,
  () => ({
    place: phone.matches ? 'tall' : 'wide',
    hour: hour(),
    computers: [true, true, true, false],
    fade: phone.matches
      ? { top: [24, 60], foot: 60, words: all('[data-words]'), soft: 30, round: 8 }
      : { top: [24, 80], foot: 112, words: all('[data-words]'), soft: 52, round: 16 },
  }),
  () =>
    top?.replaceChildren(
      ...all('noscript')
        .slice(0, 1)
        .map(
          (n) =>
            new DOMParser().parseFromString(n.textContent ?? '', 'text/html').body
              .firstElementChild ?? '',
        ),
    ),
)
hero?.removeAttribute('aria-hidden')
hero?.setAttribute('role', 'img')
hero?.setAttribute(
  'aria-label',
  words([true, true, true, false].map((on, i) => ({ name: `computer ${i + 1}`, on }))),
)

scene(document.getElementById('home-scene'), () => ({
  place: phone.matches ? 'phone' : 'home',
  hour: hour(),
  computers: [true, true, true, false],
  fade: phone.matches
    ? { foot: 22, words: all('[data-home-words]'), soft: 16 }
    : { foot: 16, left: 60, words: all('[data-home-words]') },
}))

for (const box of document.querySelectorAll<HTMLElement>('[data-on]'))
  scene(box, () => ({
    place: 'home',
    hour: hour(),
    computers: [...(box.dataset.on ?? '')].map((on) => on === '1'),
    part: { x: phone.matches ? 404 : 392, y: 112, w: 65, h: 48 },
    still: true,
  }))

// The menu of the download. It opens and holds its links without this script, which adds the keys.
// Which system is offered first was set in the <head> (system.js).
const menu = document.querySelector<HTMLDetailsElement>('.others')
if (menu) {
  const button = menu.querySelector('summary')
  const links = [...menu.querySelectorAll('a')]
  menu
    .querySelector(`.in-${document.documentElement.dataset.system}`)
    ?.setAttribute('aria-current', 'true')
  const close = () => {
    menu.open = false
  }
  menu.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && menu.open) {
      close()
      button?.focus()
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
    if (!step) return
    event.preventDefault()
    menu.open = true
    const at = links.indexOf(document.activeElement as HTMLAnchorElement)
    links[
      at < 0 ? (step > 0 ? 0 : links.length - 1) : (at + step + links.length) % links.length
    ]?.focus()
  })
  for (const link of links) link.addEventListener('click', close)
  document.addEventListener('pointerdown', (event) => {
    if (!menu.contains(event.target as Node)) close()
  })
  menu.addEventListener('focusout', (event) => {
    if (event.relatedTarget && !menu.contains(event.relatedTarget as Node)) close()
  })
}
