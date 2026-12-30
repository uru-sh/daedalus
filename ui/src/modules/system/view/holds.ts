/** What a dataset holds, by the last part of its name. */
const HOLDS: Record<string, string> = {
  backup: 'Copy of the system disk',
  books: 'Books',
  'daedalus-builds': 'Builds',
  home: 'Your folders',
  immich: 'Photos',
  media: 'Films and shows',
  movies: 'Films',
  nix: 'Programs',
  photos: 'Photos',
  root: 'The system',
  selfhost: 'Apps and databases',
  shared: 'Shared files',
  tv: 'Films and shows',
}
export const holds = (dataset: string): string => {
  const last = dataset.split('/').pop() ?? dataset
  return HOLDS[last] ?? `${last.charAt(0).toUpperCase()}${last.slice(1).replace(/[-_]/g, ' ')}`
}

/** "Copy of your folders", but "Copy of Minecraft": a name keeps its capital. */
export const copyOf = (dataset: string): string => {
  const what = holds(dataset)
  const known = HOLDS[dataset.split('/').pop() ?? dataset] !== undefined
  return `Copy of ${known ? what.charAt(0).toLowerCase() + what.slice(1) : what}`
}
