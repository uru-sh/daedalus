// What a browser shows when the server does not answer: this page, not its own.
//
// Nothing else is served from here. It keeps no file of the app and no answer,
// so it can never show an old version: every page is asked of the server first,
// and everything that is not a page (scripts, /operations, /api, streams)
// goes past it.

/** Not the app's pages: signing in, what programs call, a return from GitHub. */
const NOT_OURS = /^\/(?:access|api|operations|mcp|auth|settings\/github\/callback)(?:\/|$)/

const page = (title, doing) => `<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="color-scheme" content="light dark">
<meta http-equiv="refresh" content="5">
<title>Daedalus</title>
<style>
:root{background:light-dark(#fbfaf6,#191a1f);color:light-dark(#1b1916,#f1eee6)}
body{margin:0;font:16px/24px Geist,system-ui,sans-serif}
main{max-width:560px;padding:max(96px,12vh) 24px 24px}
h1{margin:0;font-size:36px;line-height:40px;font-weight:300;letter-spacing:-.04em}
p{margin:20px 0 0;color:light-dark(#6b675e,#a19d94)}
</style></head>
<body><main role="status"><h1>${title}</h1><p>${doing}</p></main></body></html>`

const away = () =>
  new Response(
    navigator.onLine
      ? page('The server does not answer', 'It may be off or restarting. This page keeps trying.')
      : page('This device is offline', 'This page opens when there is a network.'),
    {
      status: 503,
      headers: {
        'content-type': 'text/html; charset=utf-8',
        'cache-control': 'no-store',
        'content-security-policy': "default-src 'none'; style-src 'unsafe-inline'",
      },
    },
  )

self.addEventListener('install', () => self.skipWaiting())
self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()))
self.addEventListener('fetch', (event) => {
  const { request } = event
  if (request.mode !== 'navigate' || request.method !== 'GET') return
  if (NOT_OURS.test(new URL(request.url).pathname)) return
  event.respondWith(
    fetch(request).then((r) => (r.status >= 502 && r.status <= 504 ? away() : r), away),
  )
})
