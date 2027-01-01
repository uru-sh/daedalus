import { DASH } from '../../lib/format'
import { either } from '../on'

// What a table or a fact says where it has no figure: words, not a dash.
export const UNKNOWN = either(DASH, 'Not known')
export const NEVER = either(DASH, 'Never')
export const NONE = either(DASH, 'None')
/** Down a column of figures. */
export const ZERO = either(DASH, '0')
