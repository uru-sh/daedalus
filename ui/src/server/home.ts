// Generated from agent/controller-core/src/operations/ (./dev fix agent-generated). Do not edit.
import { operation } from '../lib/operation'
import type {
  OwnHome,
} from '../lib/operation-types'

export const addHomeAppFn = operation<
  { id: string; answers?: Record<string, boolean>; disks?: Record<string, string | null> },
  OwnHome
>('home.add_app', 'W')

export const fetchOwnHomeFn = operation<
  undefined,
  OwnHome
>('home.own', 'R')

export const setHomeModelsFn = operation<
  { on: boolean },
  OwnHome
>('home.set_models', 'W')
