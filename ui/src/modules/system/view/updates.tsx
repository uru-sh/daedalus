import { LookUpdates } from '../../../look/server/updates'
import type { UpdatesData } from '../data/updates'

export const UpdatesView = ({ d }: { d: UpdatesData }) => <LookUpdates d={d} />
