import { BasePicture, hasPicture } from '../dots'
import { Small } from '../face'
import { idOf, Mark, pictureOf } from '../mark'

/** What stands before something with a version: its picture by its mark or by its name, else a small one. */
export function PinFace({
  icon,
  name,
  base = false,
}: {
  icon: string | null
  name: string
  /** What an app here is built on, which is no app. */
  base?: boolean
}) {
  const byName = pictureOf(name.toLowerCase().replace(/[^a-z0-9]+/g, '-'))
  const id = icon === null || !hasPicture(pictureOf(idOf(icon))) ? byName : pictureOf(idOf(icon))
  if (hasPicture(id)) return <Mark id={id} size={32} />
  return base ? <BasePicture /> : <Small name="grid" />
}
