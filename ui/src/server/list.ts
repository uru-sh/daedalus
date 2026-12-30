import { fetchModuleSwitches } from './modules'
import { fetchApps } from './registry'

/** The apps of ours and the switches of the catalog's: what a list of every app is made of. */
export const fetchList = () => Promise.all([fetchApps(), fetchModuleSwitches()])
