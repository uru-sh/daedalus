import { Segmented } from '../../components/controls'
import { SettingRow } from '../../components/settings/parts'
import type { Scheme, ThemeChoice } from '../../lib/theme'

/** Light, dark or as the computer is: there is one colour, so that is all there is to choose. */
export function SchemeRow({
  value,
  saving,
  onChange,
}: {
  value: ThemeChoice
  saving: boolean
  onChange: (next: ThemeChoice) => void
}) {
  return (
    <div data-place="settings/appearance#Colour" aria-busy={saving}>
      <SettingRow
        wide
        name="Light or dark"
        note="System goes with the phone or computer you look at it on."
      >
        <Segmented<Scheme>
          label="Light or dark"
          className="h-[38px] w-full"
          value={value.scheme}
          onChange={(scheme) => onChange({ ...value, scheme })}
          options={[
            { value: 'light', label: 'Light' },
            { value: 'dark', label: 'Dark' },
            { value: 'system', label: 'System' },
          ]}
        />
      </SettingRow>
    </div>
  )
}
