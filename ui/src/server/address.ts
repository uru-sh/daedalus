// Generated from agent/controller-core/src/operations/ (./dev fix agent-generated). Do not edit.
import { operation } from '../lib/operation'
import type {
  AddressDid,
  AddressKey,
  AddressPage,
} from '../lib/operation-types'

export const closeFn = operation<
  { app: string },
  AddressDid
>('address.close', 'W')

export const copyFn = operation<
  { lives: boolean },
  AddressDid
>('address.copy', 'W')

export const keyFn = operation<
  { app: string },
  AddressKey
>('address.key', 'R')

export const fetchAddressesFn = operation<
  undefined,
  AddressPage
>('address.page', 'R')

export const pasteFn = operation<
  { address: string },
  AddressDid
>('address.paste', 'W')

export const readFn = operation<
  undefined,
  AddressDid
>('address.read', 'W')

export const removeFn = operation<
  { computer: string },
  AddressDid
>('address.remove', 'W')

export const signInFn = operation<
  undefined,
  AddressDid
>('address.sign_in', 'W')

export const signOutFn = operation<
  undefined,
  AddressDid
>('address.sign_out', 'W')
