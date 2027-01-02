import { createFileRoute } from '@tanstack/react-router'
import { LookAlerts } from '../look/happened/alerts'

// What is wrong now, what is muted on purpose, and what could not be read.

export const Route = createFileRoute('/problems')({ component: LookAlerts })
