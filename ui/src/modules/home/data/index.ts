import type { TabPayload } from '../../../lib/modules/tabs'
import type { manifest } from '../manifest'
import type { IdpData } from './signin'

export type Tabs = {
  house: object
  photos: object
  files: object
  signin: IdpData
}

export type HomeData = TabPayload<typeof manifest, Tabs>
