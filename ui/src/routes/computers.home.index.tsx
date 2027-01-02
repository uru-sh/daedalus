import { createFileRoute } from '@tanstack/react-router'
import { LookOverview } from '../look/server/overview'

export const Route = createFileRoute('/computers/home/')({ component: LookOverview })
