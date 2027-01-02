// Pictures as files, no more of the formats than the icons need: PNG and Windows' .ico, written here
// because no program for pictures is on every computer that builds this.
import { crc32, deflateSync, inflateSync } from 'node:zlib'

export type Image = { w: number; h: number; px: Uint8Array } // four bytes a pixel, alpha last

export const blank = (w: number, h = w): Image => ({ w, h, px: new Uint8Array(w * h * 4) })

const chunk = (type: string, data: Uint8Array) => {
  const body = Buffer.concat([Buffer.from(type, 'latin1'), data])
  const out = Buffer.alloc(body.length + 8)
  out.writeUInt32BE(data.length, 0)
  body.copy(out, 4)
  out.writeUInt32BE(crc32(body), body.length + 4)
  return out
}
const SIGNATURE = Buffer.from('\x89PNG\r\n\x1a\n', 'latin1')

/** Without an alpha channel when nothing is clear: Apple refuses an app's icon that has one. */
export function png({ w, h, px }: Image): Buffer {
  const clear = px.some((v, i) => i % 4 === 3 && v !== 255)
  const step = clear ? 4 : 3
  const rows = Buffer.alloc(h * (w * step + 1))
  let o = 0
  for (let y = 0; y < h; y++) {
    rows[o++] = 2 // each row as what differs from the one above
    for (let i = y * w * 4; i < (y + 1) * w * 4; i++)
      if (clear || i % 4 !== 3) rows[o++] = px[i] - (y ? px[i - w * 4] : 0)
  }
  const head = Buffer.alloc(13)
  head.writeUInt32BE(w, 0)
  head.writeUInt32BE(h, 4)
  head.set([8, clear ? 6 : 2, 0, 0, 0], 8)
  return Buffer.concat([
    SIGNATURE,
    chunk('IHDR', head),
    chunk('sRGB', Buffer.from([0])),
    chunk('IDAT', deflateSync(rows, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ])
}

/** The pixels of a file `png` wrote; another program's may use what this does not read. */
export function unpng(file: Buffer): Image {
  if (!file.subarray(0, 8).equals(SIGNATURE)) throw new Error('not a PNG')
  const w = file.readUInt32BE(16)
  const h = file.readUInt32BE(20)
  const step = file[25] === 6 ? 4 : 3
  const parts: Buffer[] = []
  for (let at = 8; at < file.length; ) {
    const long = file.readUInt32BE(at)
    if (file.toString('latin1', at + 4, at + 8) === 'IDAT')
      parts.push(file.subarray(at + 8, at + 8 + long))
    at += long + 12
  }
  const rows = inflateSync(Buffer.concat(parts))
  const out = blank(w, h)
  let o = 0
  for (let y = 0; y < h; y++) {
    if (rows[o++] !== 2) throw new Error('not a PNG of ours')
    for (let i = y * w * 4; i < (y + 1) * w * 4; i++)
      if (step === 4 || i % 4 !== 3) out.px[i] = rows[o++] + (y ? out.px[i - w * 4] : 0)
      else out.px[i] = 255
  }
  return out
}

/** Windows' icon: one PNG for each size it asks for. */
export function ico(sizes: Image[]): Buffer {
  const files = sizes.map(png)
  const head = Buffer.alloc(6 + 16 * files.length)
  head.writeUInt16LE(1, 2)
  head.writeUInt16LE(files.length, 4)
  let at = head.length
  files.forEach((file, i) => {
    const e = 6 + 16 * i
    head.set([sizes[i].w % 256, sizes[i].h % 256], e)
    head.writeUInt16LE(1, e + 4)
    head.writeUInt16LE(32, e + 6)
    head.writeUInt32LE(file.length, e + 8)
    head.writeUInt32LE(at, e + 12)
    at += file.length
  })
  return Buffer.concat([head, ...files])
}

/** What `ico` was given. */
export const unico = (file: Buffer): Image[] =>
  Array.from({ length: file.readUInt16LE(4) }, (_, i) => {
    const at = file.readUInt32LE(6 + 16 * i + 12)
    return unpng(file.subarray(at, at + file.readUInt32LE(6 + 16 * i + 8)))
  })
