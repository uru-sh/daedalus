import { type KeyboardEvent, useState } from 'react'
import type { OperatorAccount, Profile, ProfilePatch, ProfileRead } from '../core/settings/types'
import { client } from '../lib/client'
import { cn } from '../lib/cn'
import { lengthError, usernameError } from '../lib/profile-fields'
import { mailAddressError } from '../lib/site-fields'
import { Small } from '../look/face'
import { AccountMark } from '../look/mark'
import { LOOK } from '../look/on'
import { saveProfileFn } from '../server/profile'
import { SignIn, useSession } from './access/frame'
import { OwnPassword } from './access/own-password'
import { Passkeys } from './access/passkeys'
import { RecoveryRows } from './access/recovery'
import { SessionNote } from './access/session-note'
import { leaveField } from './focus-back'
import { HAS_SESSION } from './in-browser'
import { Picture } from './profile-picture'
import { SettingRow, TextField } from './settings/parts'
import { Mono, NOTE_SHOWN, SECTIONS } from './settings/shared'
import { Disc, Bar as Grey } from './skeleton'
import { Button } from './ui/button'
import { Input } from './ui/input'
import { ArrowUpRight as ArrowUpRightIcon } from './ui/signs'
import { useAction } from './use-action'
import { Section } from './viz'

// Settings › You: the person, their ways in, and the one account of theirs that is the server's.
//
// The name, the mail and the picture are Pocket ID's: a save lands at once,
// with no Apply. The password and the recovery key are the controller's own (components/access).

/** Its picture is found by its name. */
const SIGN_IN = 'Pocket ID'

export function ProfilePage({
  operator,
  profile,
}: {
  operator: OperatorAccount
  /** Null while Pocket ID is being asked. */
  profile: ProfileRead | null
}) {
  const [me] = useSession(HAS_SESSION)
  const role = me?.state === 'signed-in' ? me.role : null
  const account = profile?.ok === true ? profile.value : null
  return (
    <div className={SECTIONS}>
      {profile === null ? (
        <Asking />
      ) : profile.ok ? (
        <Person profile={profile.value} role={role} />
      ) : (
        <div className="flex flex-col items-start gap-4" data-place="settings#Profile">
          <p className={NOTE_SHOWN}>
            {HAS_SESSION && me !== undefined && me.state !== 'signed-in'
              ? 'Sign in to see your name, your mail and your picture.'
              : profile.reason}
          </p>
          {me?.state === 'signed-out' && <SignIn />}
        </div>
      )}

      <Section title="How you sign in" place="settings#Sign-in">
        <div>
          {account !== null && account.accountUrl !== '' && (
            <SettingRow
              face={
                <AccountMark
                  id={SIGN_IN.toLowerCase().replace(' ', '-')}
                  size={32}
                  name={SIGN_IN}
                />
              }
              name={SIGN_IN}
              note="Its passkeys open every app at home."
            >
              <Button asChild variant="outline" size={LOOK ? 'sm' : 'default'}>
                <a href={account.accountUrl} target="_blank" rel="noreferrer">
                  Manage
                  <ArrowUpRightIcon />
                </a>
              </Button>
            </SettingRow>
          )}
          {!HAS_SESSION ? (
            <SettingRow
              face={<Small name="lock" />}
              name="Password and recovery key"
              note="Only a signed-in browser changes them."
            >
              <Button variant="outline" onClick={() => client.openWeb('/profile')}>
                Open in the browser
                <ArrowUpRightIcon />
              </Button>
            </SettingRow>
          ) : me?.state === 'signed-in' ? (
            <>
              <Passkeys username={me.username} />
              <OwnPassword />
              {me.role === 'owner' && <RecoveryRows />}
              <SettingRow
                face={<Small name="computers" />}
                name="This browser"
                note={<SessionNote me={me} />}
              />
            </>
          ) : (
            me !== undefined && (
              <SettingRow
                face={<Small name="lock" />}
                name="Password"
                note={
                  me.state === 'off'
                    ? (me.reason ?? 'Signing in with a password is not switched on.')
                    : 'This browser is not signed in with one.'
                }
              />
            )
          )}
        </div>
      </Section>

      <Section title="On the home computer" place="settings#On the home computer">
        <div>
          <SettingRow
            name="You are"
            note="Every app runs as this account. It is made by the site files, and changed there."
          >
            <span className="text-right text-body">
              {operator.user === '' ? 'Not known' : <Mono>{operator.user}</Mono>}
              {operator.group !== '' && (
                <span className="block text-ui text-muted-foreground">group {operator.group}</span>
              )}
            </span>
          </SettingRow>
        </div>
      </Section>
    </div>
  )
}

const FACE = 'flex items-start gap-9 max-rail:flex-col max-rail:items-center max-rail:gap-6'

function Asking() {
  return (
    <div className={FACE}>
      <Disc size={112} />
      <div className="grid w-full max-w-[34rem] gap-4 pt-1">
        <Grey h={36} />
        <Grey h={36} />
        <Grey h={36} />
      </div>
    </div>
  )
}

const ROLE = { owner: 'Owner', member: 'Member', guest: 'Guest' } as const

function standing(p: Profile, role: keyof typeof ROLE | null): string {
  const groups =
    p.groups.length === 0
      ? ''
      : `In the ${p.groups.length === 1 ? 'group' : 'groups'} ${p.groups.join(', ')}.`
  return [
    role === null ? '' : `${ROLE[role]} here.`,
    groups,
    p.isAdmin ? 'Looks after Pocket ID.' : '',
  ]
    .filter((s) => s !== '')
    .join(' ')
}

function Person({ profile: p, role }: { profile: Profile; role: keyof typeof ROLE | null }) {
  const fullName = [p.firstName, p.lastName].filter((s) => s !== '').join(' ')
  const name = p.displayName || fullName || p.username
  const locked = p.managedByLdap
  return (
    <div className={LOOK ? '' : FACE} data-place="settings#Profile">
      <Picture
        profile={p}
        name={name}
        locked={locked}
        gone="Pocket ID shows your initials in its place, here and in every app."
      />
      <div className={LOOK ? '' : 'w-full min-w-0 max-w-[34rem]'} data-place="settings#Details">
        <div
          className={
            LOOK ? 'border-line border-b' : 'grid grid-cols-2 gap-x-4 gap-y-4 max-rail:grid-cols-1'
          }
        >
          <Saved
            field="firstName"
            label="First name"
            value={p.firstName}
            validate={lengthError(50)}
            disabled={locked}
          />
          <Saved
            field="lastName"
            label="Last name"
            value={p.lastName}
            validate={lengthError(50)}
            disabled={locked}
          />
          <Saved
            field="displayName"
            label="Shown as"
            value={p.displayName}
            placeholder={fullName}
            validate={lengthError(100)}
            disabled={locked}
          />
          <Saved
            field="username"
            label="User name"
            value={p.username}
            validate={usernameError}
            disabled={locked}
          />
          <div className="col-span-full">
            <Saved
              field="email"
              label="Mail"
              value={p.email}
              validate={mailAddressError}
              disabled={locked}
              hint="Each app has the new one the next time you sign in there."
            />
          </div>
        </div>
        <p
          className={cn(
            'm-0 mt-4 text-pretty text-ui text-muted-foreground',
            LOOK && 'max-rail:mt-3',
          )}
        >
          {locked
            ? 'This account comes from LDAP. Change it there.'
            : `${standing(p, role)} Saved when you leave a field.`}
        </p>
      </div>
    </div>
  )
}

type SavedProps = {
  field: keyof ProfilePatch
  label: string
  value: string
  validate: (v: string) => string | null
  disabled: boolean
  placeholder?: string
  hint?: string
}

/** Saves on blur or Enter; Escape puts the saved value back. */
function Saved(props: SavedProps) {
  // Keyed on the saved value: a save remounts the box with what Pocket ID now holds, and a refused
  // save, with its value unchanged, keeps what was typed.
  return <SavedInner key={props.value} {...props} />
}

function SavedInner({ field, label, value, validate, hint, ...rest }: SavedProps) {
  const [draft, setDraft] = useState(value)
  const { run, busy: saving, error: refused } = useAction()
  const local = validate(draft)
  const error = local ?? refused
  const commit = () => {
    const v = draft.trim()
    if (local !== null || v === value) return
    run(async () => {
      const patch: ProfilePatch = { [field]: v }
      await saveProfileFn({ data: patch })
    })
  }
  const says =
    error !== null ? (
      <span role="alert" className="block text-danger-ink first-letter:uppercase">
        {error}
      </span>
    ) : saving ? (
      'Saving'
    ) : (
      hint
    )
  const box = {
    ...rest,
    type: field === 'email' ? 'email' : 'text',
    value: draft,
    'aria-invalid': error !== null,
    onBlur: commit,
    onKeyDown: (e: KeyboardEvent<HTMLInputElement>) => {
      if (e.key === 'Enter' && local === null) leaveField(e.currentTarget)
      if (e.key === 'Escape' && draft !== value) {
        e.preventDefault()
        setDraft(value)
      }
    },
  }
  if (LOOK)
    return (
      <SettingRow wide name={label} note={says}>
        <Input
          {...box}
          aria-label={label}
          className="w-full"
          onChange={(e) => setDraft(e.target.value)}
        />
      </SettingRow>
    )
  return <TextField {...box} label={label} onValue={setDraft} hint={says} />
}
