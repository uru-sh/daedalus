import { DRAWN, files, last } from './dots'

// Every picture in dots of an app and of an outside account, in one piece of their own that the pages load
// before they draw (controller-web/main.tsx). No list names them: a picture is found by its file.

/** By the folder's name, or by the file's own where it is not `icon`. */
const appOf = (path: string) =>
  last(path) === 'icon' ? (path.split('/').at(-2) ?? '') : last(path)
DRAWN.big = files(
  import.meta.glob<string>(
    [
      '../../../nix/{modules,providers}/**/*.dots.txt',
      '../../../look/icons/accounts/*.dots.txt',
      // Written out from here: `!**/` would begin at ui/ and leave the small ones in.
      '!../../../{nix,look}/**/*.small.dots.txt',
    ],
    { query: '?raw', import: 'default', eager: true },
  ),
  appOf,
)
/** The same thing drawn for 20 px, beside the large one. */
DRAWN.small = files(
  import.meta.glob<string>(
    [
      '../../../nix/{modules,providers}/**/*.small.dots.txt',
      '../../../look/icons/accounts/*.small.dots.txt',
    ],
    { query: '?raw', import: 'default', eager: true },
  ),
  appOf,
)
