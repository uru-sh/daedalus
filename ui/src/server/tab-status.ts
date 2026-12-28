// Generated from agent/controller-core/src/operations/ (./dev fix agent-generated). Do not edit.
import { operation } from '../lib/operation'
import type {
  TabStatus,
} from '../lib/operation-types'

export const fetchTabStatus = operation<
  { module: string },
  TabStatus
>('tab_status.tab_status', 'R')
