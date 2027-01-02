import type { ReactNode } from 'react'
import type { BoxSettings, IntegrationStatus } from '../../core/settings/types'
import type { SiteEdit } from '../../core/site'
import type { Accounts as AccountsData, EndingList } from '../../lib/operation-types'
import { useSettled } from '../../lib/settled'
import { AccountMark } from '../../look/mark'
import { Values } from '../../look/settings/parts'
import { Ago } from '../ago'
import { SidePanel } from '../parts/panel'
import { Button } from '../ui/button'
import { Section } from '../viz'
import { TokenState, usersOf } from './account-bits'
import { Ends, endOf } from './account-dates'
import { CloudflarePanel } from './cloudflare'
import { APP_STATE, type GithubAppProps, GithubPanel } from './github-app'
import { MailPanel, mailState } from './mail'
import { MaybeAwait } from './maybe-await'
import { DotsRow, StateWord } from './parts'
import { ExtLink, NOTE_SHOWN, Pending, SECTIONS } from './shared'
import { PanelFacts } from './side-panel'
import { SiteUnwritten } from './site-fields'
import { VercelPanel } from './vercel'

// Settings › Accounts: each account outside this home that the server holds a key for. A row says
// what it is for and whether it works; its panel holds what is set, what uses it and the form that
// replaces its key. What is set is known at once; whether it works is asked of the service behind
// the page (kept five minutes), and `status` is null until then. No key's value ever comes here.

export type { GithubAppProps }

const VERCEL = (size: number) => <AccountMark id="vercel" size={size} />

/** An account outside: its picture, or the first letter of its name where nobody drew one. */
const faceOf = (id: string, name: string, size: number) => (
  <AccountMark id={id} name={name} size={size} />
)

const NONE: Promise<EndingList | null> = Promise.resolve(null)

const KNOWN = ['github', 'cloudflare', 'vercel']

export function Accounts({
  settings,
  status,
  accounts,
  dates,
  edit,
  github,
  open,
  onOpen,
}: {
  settings: BoxSettings['integrations']
  status: IntegrationStatus | null
  accounts: AccountsData | null
  dates: Promise<EndingList> | null
  edit: SiteEdit
  github: GithubAppProps
  /** The row whose panel is open. */
  open: string | null
  onOpen: (id: string | null) => void
}) {
  const { app } = github
  const reads = status?.installations.filter((i) => i.state === 'ok').length
  const others = Object.keys(accounts?.accounts ?? {})
    .filter((id) => !KNOWN.includes(id))
    .sort()
  const rows = ['github', 'cloudflare', 'vercel', 'mail', ...others]
  const ends = useSettled('accounts/dates', dates ?? NONE)
  const row = (id: string) => ({
    open: open === id,
    onOpen: () => onOpen(open === id ? null : id),
  })
  /** How it is, and first of all that its key ends soon. */
  const how = (id: string, state: ReactNode) => {
    const end = endOf(ends ?? null, id)
    if (end === null) return { state }
    return {
      state: <span className="whitespace-nowrap text-foreground">{end}</span>,
      act: (
        <Button size="sm" variant="outline" onClick={() => onOpen(id)}>
          Renew
        </Button>
      ),
    }
  }
  const panel = {
    onClose: () => onOpen(null),
    onStep: (by: 1 | -1) =>
      onOpen(rows[(rows.indexOf(open ?? '') + by + rows.length) % rows.length] ?? null),
  }
  const other = open !== null && others.includes(open) ? open : null
  return (
    <div className={SECTIONS}>
      <div className={'[&>[data-place]:nth-last-child(1_of_[data-place])]:border-b'}>
        <SiteUnwritten edit={edit} />
        <DotsRow
          {...row('github')}
          place="settings/accounts#GitHub App"
          icon="/icon-github.svg"
          name="GitHub"
          detail={
            reads === undefined || reads === 0
              ? 'Builds your apps.'
              : `Builds your apps, and reads ${String(reads)} ${reads === 1 ? 'account' : 'accounts'}.`
          }
          {...how(
            'github',
            app === null ? (
              <Pending className="w-20" />
            ) : (
              <StateWord state={APP_STATE[app.state].state}>{APP_STATE[app.state].label}</StateWord>
            ),
          )}
        />
        <DotsRow
          {...row('cloudflare')}
          place="settings/accounts#Cloudflare"
          icon="/icon-cloudflare.svg"
          name="Cloudflare"
          detail={'Your name on the internet, and the way in from outside.'}
          {...how(
            'cloudflare',
            <TokenState
              configured={settings.cloudflare.tokenConfigured}
              check={status?.cloudflare.token}
            />,
          )}
        />
        <DotsRow
          {...row('vercel')}
          place="settings/accounts#Vercel"
          face={VERCEL(32)}
          name="Vercel"
          detail={'Shows the sites you have there.'}
          {...how(
            'vercel',
            <TokenState
              configured={settings.vercel.tokenConfigured}
              check={status?.vercel.token}
            />,
          )}
        />
        <DotsRow
          {...row('mail')}
          place="settings/accounts#Mail relay"
          icon="/icon-gmail.svg"
          name="Mail"
          detail={'Sends every alert, through Gmail.'}
          state={mailState(status)}
        />
        {others.map((id) => (
          <DotsRow
            key={id}
            {...row(id)}
            place="settings/accounts#Other accounts"
            face={faceOf(id, accounts?.accounts[id]?.label ?? id, 32)}
            name={accounts?.accounts[id]?.label ?? id}
            detail={<>{usersOf(accounts, id)}.</>}
          />
        ))}
        {status !== null && (
          <p className="m-0 mt-3 text-note text-muted-foreground">
            Asked <Ago at={status.checkedAt} />, at most every five minutes
          </p>
        )}
      </div>

      {dates !== null && (
        <MaybeAwait
          resetKey="accounts"
          slot="dates"
          promise={dates}
          render={(list) => <Ends list={list} onAccount={onOpen} />}
        />
      )}

      <Section title="At home" place="settings/accounts#On this box">
        <Values
          rows={[
            {
              k: 'Images are kept in',
              v:
                settings.registryUrl === '' ? (
                  'Nowhere yet'
                ) : (
                  <ExtLink href={settings.registryUrl} />
                ),
            },
            {
              k: 'Charts are read from',
              v:
                settings.grafanaUrl === '' ? 'Nowhere yet' : <ExtLink href={settings.grafanaUrl} />,
            },
          ]}
        />
      </Section>

      {open === 'github' && (
        <GithubPanel
          {...panel}
          {...github}
          owner={settings.github.owner}
          installations={status?.installations ?? null}
          users={usersOf(accounts, 'github')}
        />
      )}
      {open === 'cloudflare' && (
        <CloudflarePanel
          {...panel}
          settings={settings.cloudflare}
          status={status?.cloudflare}
          users={usersOf(accounts, 'cloudflare')}
        />
      )}
      {open === 'vercel' && (
        <VercelPanel
          {...panel}
          face={VERCEL(48)}
          configured={settings.vercel.tokenConfigured}
          status={status?.vercel}
          users={usersOf(accounts, 'vercel')}
        />
      )}
      {open === 'mail' && <MailPanel {...panel} edit={edit} status={status} />}
      {other !== null && (
        <SidePanel
          {...panel}
          over="Account"
          face={faceOf(other, accounts?.accounts[other]?.label ?? other, 48)}
          title={accounts?.accounts[other]?.label ?? other}
        >
          <PanelFacts rows={[{ k: 'Used by', v: usersOf(accounts, other) }]} />
          <p className={NOTE_SHOWN}>
            Its key is a file in the vault, and is replaced there. This page has no form for it.
          </p>
        </SidePanel>
      )}
    </div>
  )
}
