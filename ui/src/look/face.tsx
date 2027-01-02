import type { Concern, HappenedKind, Owner } from '../host/controller/generated'
import { AppPicture, Icon, type IconName } from './dots'
import { pictureOf } from './mark'

// What stands before a name, 32 px wide: an app's picture, a computer, or a picture of the menu.

/** An app or a service by its picture, or by the first letter of its name. */
export function OwnerPicture({
  owner,
  size = 1,
  className,
}: {
  owner: Owner
  size?: 1 | 2
  className?: string
}) {
  const id = owner.kind === 'module' ? pictureOf(owner.id) : owner.id
  return (
    <AppPicture
      id={id}
      name={owner.name}
      whose={owner.kind === 'app' ? 'own' : undefined}
      size={size}
      {...(className === undefined ? {} : { className })}
    />
  )
}

/** A picture of the menu in the middle of its 32 px. */
export const Small = ({ name }: { name: IconName }) => (
  <span className="grid size-8 flex-none place-items-center text-foreground">
    <Icon name={name} />
  </span>
)

const CONCERN: Record<Concern['kind'], IconName> = {
  service: 'alerts',
  unit: 'settings',
  alert: 'alerts',
  disk: 'files',
  backup: 'files',
  job: 'waiting',
  computer: 'computers',
}
export function FaceOf({ concern: { kind, owner } }: { concern: Concern }) {
  return owner !== null && kind !== 'disk' && owner.kind !== 'os' ? (
    <OwnerPicture owner={owner} />
  ) : (
    <Small name={CONCERN[kind]} />
  )
}

export const HAPPENED: Record<HappenedKind, IconName> = {
  update: 'updates',
  build: 'build',
  deploy: 'grid',
  settings: 'settings',
  restart: 'updates',
  computer: 'computers',
}
