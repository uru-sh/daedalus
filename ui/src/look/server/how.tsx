import { Open } from '../part'
import { useVerdict } from '../reads'

/** What the home computer is and how it is, in one line. */
export function HowItIs() {
  const { value, failed } = useVerdict()
  if (value === null)
    return failed ? (
      'Home computer. How it is could not be read now.'
    ) : (
      <Open w={216} h={12} className="my-[5px]" />
    )
  const { status, says } = value.home
  const fine = status !== 'down' && status !== 'attention'
  return (
    <>
      Home computer, Linux.{' '}
      <span className={fine ? '' : 'font-medium text-bad'}>
        {fine ? 'All is well.' : `${says.replace(/\.$/, '')}.`}
      </span>
    </>
  )
}
