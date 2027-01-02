// Generated from agent/controller-core/src/operations/ (./dev fix agent-generated). Do not edit.
import { operation } from '../lib/operation'
import type {
  AppPlaces,
  LivesWhere,
  PlacedApp,
  Placing,
} from '../lib/operation-types'

export const forgetAppPlaceFn = operation<
  { app: string },
  Placing
>('apps.forget_place', 'W')

export const fetchPlacedAppsFn = operation<
  undefined,
  PlacedApp[]
>('apps.placed', 'R')

export const fetchAppPlacesFn = operation<
  { app: string },
  AppPlaces | null
>('apps.places', 'R')

export const putAppFn = operation<
  { app: string; computer: string; values: Record<string, string>; answers?: Record<string, boolean>; disks?: Record<string, string | null> },
  Placing
>('apps.put', 'W')

export const takeAppOffFn = operation<
  { app: string; delete: boolean },
  Placing
>('apps.take_off', 'W')

export const fetchHomesFn = operation<
  undefined,
  LivesWhere | null
>('homes.list', 'R')
