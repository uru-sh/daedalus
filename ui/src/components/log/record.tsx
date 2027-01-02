import type { ReactNode } from 'react'
import { either } from '../../look/on'

// Preserve the spelling of values, including large integers, duplicate keys
// and escapes. Only run on records already parsed successfully as JSON5.
export function formatRecord(raw: string) {
  const token = /\s+|"(?:[^"\\]|\\[\s\S])*"|'(?:[^'\\]|\\[\s\S])*'|[{}[\],:]|[^\s{}[\],:"'/]+/gy
  const parts: { text: string; tone: string; offset: number }[] = []
  let depth = 0
  let previous = ''
  let at = 0
  while (at < raw.length) {
    const match = token.exec(raw)
    if (!match || parts.length >= 1024) return null
    at = token.lastIndex
    const text = match[0]
    if (!text.trim()) continue
    const closing = text === '}' || text === ']'
    const opening = text === '{' || text === '['
    const opened = previous === '{' || previous === '['
    if (closing) depth--
    if (depth < 0 || depth > 24) return null
    const newline = closing ? !opened : opened || previous === ','
    const space = newline ? `\n${'  '.repeat(depth)}` : previous === ':' ? ' ' : ''
    let tone = 'text-muted-foreground'
    if (!closing && !opening && text !== ',' && text !== ':') {
      if (previous === '{' || (previous === ',' && /^\s*:/.test(raw.slice(at))))
        tone = 'text-foreground font-medium'
      else if (/^["']/.test(text)) tone = 'text-foreground'
      else if (text === 'null') tone = 'text-muted-foreground italic'
      else if (text === 'true' || text === 'false') tone = 'text-muted-foreground font-medium'
      else tone = 'text-foreground tabular-nums'
    }
    parts.push({ text: space + text, tone, offset: match.index })
    if (opening) depth++
    previous = text
  }
  return depth === 0 ? parts : null
}

/** A line as it was written: a record laid out, anything else as it is. */
export function RecordText({ raw }: { raw: string }) {
  const parts = /^\s*[[{]/.test(raw) ? formatRecord(raw) : null
  return (
    <pre
      dir="ltr"
      className={either(
        'm-0 mt-2 max-h-72 overflow-auto whitespace-pre-wrap rounded-[10px] bg-raised px-3.5 py-3 font-mono text-note [overflow-wrap:anywhere]',
        'm-0 mt-3 max-h-80 overflow-auto whitespace-pre-wrap font-mono text-axis leading-[18px] [overflow-wrap:anywhere]',
      )}
    >
      {parts === null
        ? raw
        : parts.map((part) => (
            <span className={part.tone} key={part.offset}>
              {part.text}
            </span>
          ))}
    </pre>
  )
}
// Limit markup even when a one-character filter matches an entire line.
export function highlight(text: string, filter: string, limit = 64) {
  if (!filter) return text
  const spans: ReactNode[] = []
  let from = 0
  for (let i = 0; i < limit; i++) {
    const at = text.indexOf(filter, from)
    if (at < 0) break
    spans.push(
      text.slice(from, at),
      <mark
        className={either(
          'bg-warning/30 text-foreground',
          'border-gold border-b-2 bg-transparent text-inherit',
        )}
        key={at}
      >
        {filter}
      </mark>,
    )
    from = at + filter.length
  }
  return [...spans, text.slice(from)]
}
