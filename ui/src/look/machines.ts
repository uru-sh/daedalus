import { dots } from '../../../look/dots'
import laptop from '../../../look/icons/computer-laptop.txt?raw'
import pc from '../../../look/icons/computer-pc.txt?raw'
import phone from '../../../look/icons/computer-phone.txt?raw'
import server from '../../../look/icons/computer-server.txt?raw'
import tablet from '../../../look/icons/computer-tablet.txt?raw'
import watch from '../../../look/icons/computer-watch.txt?raw'

// A machine by our own drawing, for the pages that still show it as a file: 32 dots in the middle of
// the 36 px those pages give it, so one dot is one pixel.

const file = (text: string) => {
  const { path, w, h } = dots(text)
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${String((w - 36) / 2)} ${String((h - 36) / 2)} 36 36" shape-rendering="crispEdges"><path d="${path}"/></svg>`
  return { src: `data:image/svg+xml,${encodeURIComponent(svg)}`, invert: true }
}

export const MACHINES: Record<string, { src: string; invert: boolean }> = {
  box: file(server),
  windows: file(pc),
  linux: file(pc),
  macos: file(laptop),
  ios: file(phone),
  ipados: file(tablet),
  watchos: file(watch),
}
