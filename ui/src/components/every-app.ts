import { fetchModuleSwitches } from '../server/modules'
import { fetchApps } from '../server/registry'

/** The apps of ours and the switches of the catalog's: what a list of every app is made of. */
export const fetchList = () => Promise.all([fetchApps(), fetchModuleSwitches()])
