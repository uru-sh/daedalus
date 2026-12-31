/** The system to offer first: `mac`, `windows`, `linux`, or `phone` for a phone or tablet, where Uru
 * cannot be installed. The page puts this in its <head> as it is, so it runs before the first paint. */
export function systemOf({ userAgentData, userAgent, maxTouchPoints }) {
  const said = `${(userAgentData && userAgentData.platform) || ''} ${userAgent}`
  if (/iPhone|iPad|iPod|Android/.test(said)) return 'phone'
  if (/Windows/.test(said)) return 'windows'
  // an iPad says that it is a Mac, and no Mac has a touch screen
  if (/Mac/.test(said)) return maxTouchPoints > 1 ? 'phone' : 'mac'
  return /Linux|X11|CrOS/.test(said) ? 'linux' : 'mac'
}
