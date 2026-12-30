// Generated from agent/controller-core/src/operations/ (./dev fix agent-generated). Do not edit.
import { operation } from '../lib/operation'
import type {
  Accounts,
  Offers,
} from '../lib/operation-types'

export const fetchAccounts = operation<
  undefined,
  Accounts | null
>('accounts.list', 'R')

export const fetchOffers = operation<
  undefined,
  Offers | null
>('roles.list', 'R')
