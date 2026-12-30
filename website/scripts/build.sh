#!/usr/bin/env bash
# The site as GitHub Pages serves it, and that its pages are there. Run by ./dev check website-build.
set -euo pipefail
cd "$(dirname "$0")/.."
# The installers are served from the site at a fixed address, so the install line never names a
# version: the script itself finds the newest release. Copied from agent/, never committed here.
cp ../agent/install.ps1 ../agent/install.sh public/
pnpm build
# The front page is a build of its own (vite.landing.ts).
grep -q "Turn a computer you own" dist/client/index.html
for f in integrations/index.html docs/index.html install.ps1 install.sh; do
  test -f "dist/client/$f" || { echo "dist/client/$f is not there" >&2; exit 1; }
done
