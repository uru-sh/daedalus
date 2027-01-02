import { useRef, useState } from 'react'
import type { Profile } from '../core/settings/types'
import { client } from '../lib/client'
import { type PictureType, pictureFileError } from '../lib/profile-fields'
import { resetProfilePictureFn, uploadProfilePictureFn } from '../server/profile'
import { AskFirst } from './settings/ask-first'
import { Letter, SettingRow } from './settings/parts'
import { Button } from './ui/button'
import { useAction } from './use-action'

// The person's picture in Settings › You: shown, changed and taken away.

async function toBase64(file: File): Promise<string> {
  const bytes = new Uint8Array(await file.arrayBuffer())
  let binary = ''
  // In slices: spreading a whole photo into one call overflows the stack.
  for (let i = 0; i < bytes.length; i += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  }
  return btoa(binary)
}

export function Picture({
  profile: p,
  name,
  locked,
  gone,
}: {
  profile: Profile
  name: string
  locked: boolean
  /** What stands there once it is removed. */
  gone: string
}) {
  const fileInput = useRef<HTMLInputElement>(null)
  // The picture's URL carries `pictureVersion`, which the server bumps on a change; the reload after
  // each call is what fetches it, here and in the bar.
  const { run, busy, error: refused, what } = useAction()
  const [asking, setAsking] = useState(false)
  const [problem, setProblem] = useState<string | null>(null)
  const error = problem ?? refused
  // The version that would not load: the letter stands in until there is another.
  const [broken, setBroken] = useState<number | null>(null)

  const onFile = (file: File | undefined) => {
    if (file === undefined) return
    const bad = pictureFileError(file.type, file.size)
    setProblem(bad)
    if (bad !== null) return
    run(
      async () =>
        uploadProfilePictureFn({
          data: { contentType: file.type as PictureType, base64: await toBase64(file) },
        }),
      { what: 'upload' },
    )
  }

  const field = (
    <input
      ref={fileInput}
      type="file"
      accept="image/png,image/jpeg"
      className="sr-only"
      tabIndex={-1}
      aria-hidden
      onChange={(e) => {
        onFile(e.target.files?.[0])
        e.target.value = ''
      }}
    />
  )
  const face = (size: number) =>
    broken === p.pictureVersion ? (
      <span className="block">
        <Letter name={name} size={size} />
      </span>
    ) : (
      <img
        onError={() => setBroken(p.pictureVersion)}
        src={client.picture(`profile-picture?v=${String(p.pictureVersion)}`)}
        alt={name}
        width={size}
        height={size}
        style={{ width: size, height: size }}
        className={`rounded-full object-cover ${busy ? 'opacity-50' : ''}`}
      />
    )
  const ask = (
    <AskFirst
      asked={
        asking
          ? {
              title: 'Remove your picture?',
              detail: gone,
              yes: 'Remove',
              go: () => {
                setProblem(null)
                run(() => resetProfilePictureFn())
              },
            }
          : null
      }
      onClose={() => setAsking(false)}
    />
  )
  return (
    <div data-place="settings#Actions">
      {field}
      <SettingRow
        name="Picture"
        note={
          error !== null ? (
            <span role="alert" className="text-danger-ink">
              {error}
            </span>
          ) : (
            'PNG or JPEG, up to 5 MB.'
          )
        }
      >
        {face(44)}
        {!locked && (
          <>
            <Button
              variant="outline"
              className="ml-2"
              disabled={busy}
              onClick={() => fileInput.current?.click()}
            >
              {busy && what === 'upload' ? 'Changing it' : 'Choose'}
            </Button>
            <Button variant="outline" disabled={busy} onClick={() => setAsking(true)}>
              {busy && what !== 'upload' ? 'Removing it' : 'Remove'}
            </Button>
          </>
        )}
      </SettingRow>
      {ask}
    </div>
  )
}
