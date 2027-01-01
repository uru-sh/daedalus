import { type ClassValue, clsx } from 'clsx'
import { extendTailwindMerge } from 'tailwind-merge'

/** The type scale of theme.css: unnamed here, `text-note` would read as a
    colour and drop the real one beside it. */
const twMerge = extendTailwindMerge({
  extend: {
    classGroups: {
      'font-size': [
        { text: ['axis', 'note', 'ui', 'body', 'state', 'detail', 'section', 'sub', 'title'] },
      ],
      shadow: [{ shadow: ['float', 'edge', 'line', 'bad', 'pen'] }],
    },
  },
})

/**
 * Join class names, letting the LAST conflicting Tailwind utility win, so a
 * component can take `className` from a caller and have it override its own.
 */
export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs))
}
