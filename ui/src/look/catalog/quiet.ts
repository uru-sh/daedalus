import { either } from '../on'

// Red says something is wrong. What only waits, is on, or is a version behind was amber in the old
// look, and is plain in the new one.

/** For a figure. */
export const PLAIN = either<'warn' | undefined>('warn', undefined)

/** For a word beside a name. */
export const NOTED = either<'warn' | 'info'>('warn', 'info')
