import { defineViews } from '../../../lib/modules/tabs'
import type { Tabs } from '../data'
import { manifest } from '../manifest'

// The Health pages — a person's record, then what feeds it.
//
// The record is drawn by its module's own page (D19). The tool servers' pages
// come with their modules, and an app's own from its folder: no row here.
export const views = defineViews<typeof manifest, Tabs, 'record'>(manifest, {}, ['record'])
