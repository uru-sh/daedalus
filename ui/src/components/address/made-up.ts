import type { AddressApp, AddressPage } from '../../host/controller/generated'

// A home that is nobody's, for the tests.

export const PHOTOS: AddressApp = {
  app: 'photos',
  name: 'Photos',
  computer: 'k1',
  computerName: 'Mac mini',
  runs: true,
  cannot: null,
  byPort: false,
  atHome: 'http://mac-mini.local:8501',
  address: null,
}

export const ADDRESS = {
  address: 'https://photos.example.com',
  open: true,
  last: null,
  problem: null,
  again: false,
}

export const PAGE: AddressPage = {
  offered: true,
  broken: null,
  signIn: { is: 'out', page: null, error: null, mayBeOpen: null, domains: [] },
  apps: [PHOTOS],
  left: [],
  job: null,
  header: 'X-Door-Key',
  inClear:
    'Give an app on your phone the whole address, with https:// in front. With http:// it would send the key where others on the way can read it.',
}

export const DOMAIN = { name: 'example.com', account: 'The Fields', answers: true }
export const LEFT = {
  name: 'photos.example.com',
  app: 'photos',
  computer: 'k1',
  account: 'The Fields',
}
export const JOB = {
  app: 'photos',
  computer: 'k1',
  step: 'tunnel' as const,
  over: false,
  error: null,
  taken: false,
  copy: null,
}
export const IN = { ...PAGE.signIn, is: 'in' as const, domains: [DOMAIN] }
