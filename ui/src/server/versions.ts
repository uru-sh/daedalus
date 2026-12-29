// Generated from agent/controller-core/src/operations/ (./dev fix agent-generated). Do not edit.
import { operation } from '../lib/operation'
import type {
  VersionOutcome,
  VersionUpdateStatus,
} from '../lib/operation-types'

export const requestVersionUpdateFn = operation<
  { target: string; values: Record<string, string> },
  VersionOutcome
>('version.update', 'W')

export const fetchVersionUpdateStatus = operation<
  undefined,
  VersionUpdateStatus
>('versions.version_update_status', 'R')
