import type { TabPayload } from '../../../lib/modules/tabs'
import type { manifest } from '../manifest'

export type Tabs = {
  record: object
}

export type HealthData = TabPayload<typeof manifest, Tabs>
