import type { NavigateOptions } from '@tanstack/react-router'
import { KeyRound, type LucideIcon, Settings } from 'lucide-react'
import type { Duty } from '../../host/controller/generated'
import { Face, Row, Rows } from '../home/rows'

// What a home needs once: each is done by one computer, for every other.

const DUTIES: Record<
  Exclude<Duty, 'unknown'>,
  { icon: LucideIcon; name: string; what: string; to: NavigateOptions }
> = {
  settings: {
    icon: Settings,
    name: 'Settings',
    what: 'Keeps what you choose, and tells the others',
    to: { to: '/settings', search: { tab: 'general' } },
  },
  'sign-in': {
    icon: KeyRound,
    name: 'Sign-in',
    what: 'Checks who a person is',
    to: { to: '/settings', search: { tab: 'people' } },
  },
}

export function Duties({ duties }: { duties: readonly Duty[] }) {
  return (
    <Rows label="What it keeps for the others">
      {duties.map((duty) => {
        if (duty === 'unknown') return null
        const { icon, name, what, to } = DUTIES[duty]
        return <Row tight key={duty} to={to} face={<Face icon={icon} />} name={name} what={what} />
      })}
    </Rows>
  )
}
