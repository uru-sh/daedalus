// Pictures made of dots, kept as text: one line for each row, `#` is ink and `.` is paper. Icons of
// apps and computers have 32 x 32, those of the menu 20 x 20. One dot is 1, 2 or 3 CSS px, never a
// part of one.

/** The name, 24 x 12. */
export const NAME = `
##....##................
##....##................
##....##................
##....##..##.###.##...##
##....##..######.##...##
##....##..###....##...##
##....##..##.....##...##
##....##..##.....##...##
##....##..##.....##...##
###..###..##.....##..###
.######...##.....#######
..####....##......###.##`

/** The ink of a picture as one SVG path, and its size in dots. */
export function dots(text: string) {
  const rows = text.trim().split('\n')
  let path = ''
  rows.forEach((row, y) => {
    for (const run of row.matchAll(/#+/g))
      path += `M${run.index} ${y}h${run[0].length}v1h-${run[0].length}z`
  })
  return { path, w: rows[0]?.length ?? 0, h: rows.length }
}

/** The picture in the colour of the text around it. Without a `label` a screen reader skips it. */
export function dotsSvg(text: string, size: 1 | 2 | 3 = 1, label?: string) {
  const { path, w, h } = dots(text)
  const said = label ? `role="img" aria-label="${label}"` : 'aria-hidden="true"'
  return `<svg width="${w * size}" height="${h * size}" viewBox="0 0 ${w} ${h}" shape-rendering="crispEdges" fill="currentColor" ${said}><path d="${path}"/></svg>`
}

/** How full something is, 0 to 1: gold up to a line of ink, then open dots. `w` in dots of 2 px. */
export function barSvg(full: number, w: number, off = false) {
  const end = Math.min(w - 1, Math.round(w * full))
  let open = ''
  for (let x = 0; x < w; x += 2) if (x > end) open += `M${x} ${x % 4 ? 3 : 1}h1v1h-1z`
  let part = `<path fill="var(--gold)" d="M0 0h${end}v4h-${end}z"/>`
  if (off) {
    let half = ''
    for (let y = 0; y < 4; y++) for (let x = y % 2; x < end; x += 2) half += `M${x} ${y}h1v1h-1z`
    part = `<path fill="var(--muted)" d="${half}"/>`
  }
  return `<svg width="${w * 2}" height="8" viewBox="0 0 ${w} 4" shape-rendering="crispEdges" aria-hidden="true">${part}<path fill="var(--muted)" d="${open}"/><path fill="var(--ink)" d="M${end} 0h1v4h-1z"/></svg>`
}
