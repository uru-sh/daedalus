// Generated from agent/src (src/ts.rs). Do not edit: change the Rust type,
// then run ./dev fix agent-generated.

export const MARK = "[redacted]"

export const ESCAPES = "\\x1b\\[[0-?]*[ -/]*[@-~]|\\x9b[0-?]*[ -/]*[@-~]|\\x1b\\][^\\x07\\x1b]*(?:\\x07|\\x1b\\\\)|\\x1b[@-_]"

/** Each a pattern and its flags; its two groups are what stays. */
export const SHAPES: [string, string][] = [
  ["()-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----[\\s\\S]*?(?:-----END [A-Z0-9 ]*-----|$)()", 'g'],
  ["()^[\\s\\S]*?-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----()", 'g'],
  ["()github_pat_[A-Za-z0-9_]+()", 'g'],
  ["()gh[opusr]_[A-Za-z0-9_]{20,}()", 'g'],
  ["(?<![A-Za-z0-9_-])()eyJ[A-Za-z0-9_-]{8,}\\.[A-Za-z0-9_-]{8,}\\.[A-Za-z0-9_-]*()", 'g'],
  ["(?<![A-Za-z0-9])()sk-[A-Za-z0-9_-]{16,}()", 'g'],
  ["()AKIA[0-9A-Z]{16}()", 'g'],
  ["()xox[baprs]-[A-Za-z0-9-]{10,}()", 'g'],
  ["()AIza[0-9A-Za-z_-]{35}()", 'g'],
  ["(x-access-token:)[^@\\s]+()", 'g'],
  ["(x-access-token%3A)[^@%\\s]+()", 'gi'],
  ["(?<![A-Za-z0-9+.-])([a-z][a-z0-9+.-]*://[^\\s:@/]*:)[^\\s/]+(@)", 'gi'],
  ["(\"auth\"\\s*:\\s*\")[A-Za-z0-9+/=]+(\")", 'g'],
  ["((?:authorization|_authToken)\\\\?[\"']?\\s*[:=]\\s*\\\\?[\"']?(?:(?:basic|bearer|token)\\s+)?)[^\\s\"'\\\\,;]+()", 'gi'],
]
