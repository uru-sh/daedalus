// node --test website/landing/system.test.js
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { systemOf } from './system.js'

const chrome = '(KHTML, like Gecko) Chrome/143.0.0.0'
const mac = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit'
const safari = `${mac}/605.1.15 (KHTML, like Gecko) Version/26.1 Safari/605.1.15`
const windows = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36'
const android = 'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36'

const BROWSERS = [
  ['Mac, Safari', 'mac', safari],
  ['Mac, Chrome', 'mac', `${mac}/537.36 ${chrome} Safari/537.36`, 'macOS'],
  ['Windows, Edge', 'windows', `${windows} ${chrome} Safari/537.36 Edg/143.0.0.0`, 'Windows', 10],
  ['Windows, Chrome', 'windows', `${windows} ${chrome} Safari/537.36`, 'Windows'],
  [
    'Linux, Firefox',
    'linux',
    'Mozilla/5.0 (X11; Linux x86_64; rv:146.0) Gecko/20100101 Firefox/146.0',
  ],
  [
    'Linux, Chrome',
    'linux',
    `Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 ${chrome} Safari/537.36`,
    'Linux',
  ],
  [
    'iPhone, Safari',
    'phone',
    'Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Mobile/15E148 Safari/604.1',
    undefined,
    5,
  ],
  ['iPad, Safari, which says Mac', 'phone', safari, undefined, 5],
  [
    'iPad, asked for the page of a phone',
    'phone',
    'Mozilla/5.0 (iPad; CPU OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Mobile/15E148 Safari/604.1',
    undefined,
    5,
  ],
  ['Android phone, Chrome', 'phone', `${android} ${chrome} Mobile Safari/537.36`, 'Android', 5],
  ['Android tablet, Chrome', 'phone', `${android} ${chrome} Safari/537.36`, 'Android', 5],
  [
    'Android, Firefox',
    'phone',
    'Mozilla/5.0 (Android 16; Mobile; rv:146.0) Gecko/146.0 Firefox/146.0',
    undefined,
    5,
  ],
]

for (const [name, expected, userAgent, platform, maxTouchPoints = 0] of BROWSERS)
  test(name, () => {
    assert.equal(
      systemOf({ userAgent, maxTouchPoints, userAgentData: platform && { platform } }),
      expected,
    )
  })
