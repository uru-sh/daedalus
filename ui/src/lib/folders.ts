import { client } from './client/index.ts'

// The apps this home knows from their folders: what each is called, what it is and its picture. The
// home says it with the first answer (lib/operation.ts), so nothing here names an app.

export type Folder = {
  id: string
  name: string
  about: string
  category: string
  /** Its name on the network, where it has one. */
  host?: string
  /** What this home does not do for it yet. */
  says?: string[]
}

let all: ReadonlyMap<string, Folder> = new Map()

const isFolder = (v: unknown): v is Folder => {
  if (typeof v !== 'object' || v === null) return false
  const f = v as Record<string, unknown>
  return ['id', 'name', 'about', 'category'].every((k) => typeof f[k] === 'string')
}

export function keepFolders(said: unknown): void {
  const list: readonly unknown[] = Array.isArray(said) ? said : []
  all = new Map(list.filter(isFolder).map((f) => [f.id, f]))
}

export const folderOf = (id: string): Folder | undefined => all.get(id)

/** The app that answers at a name, by its first word. */
export const folderAt = (label: string): Folder | undefined =>
  [...all.values()].find((f) => f.host?.split('.')[0] === label)

/** What this home does not do for an app yet: the reader's sentences, which end without a full stop. */
export const notYet = (id: string): readonly string[] =>
  (folderOf(id)?.says ?? []).map((s) => `${s}.`)

/** Where a picture is read from: a folder's (`icons/notes`) at the home, any other is a file of ours. */
export function pictureAt(src: string): string {
  const id = /^\/?icons\/([a-z0-9-]+)$/.exec(src)?.[1]
  return id === undefined ? src : client.picture(`icons/${id}`)
}
