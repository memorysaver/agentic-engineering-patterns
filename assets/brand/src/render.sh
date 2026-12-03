#!/usr/bin/env bash
# Render the AEP brand PNGs from the HTML sources in this folder with headless Chromium.
#   bash assets/brand/src/render.sh            (needs chromium or google-chrome on PATH)
set -euo pipefail
src="$(cd "$(dirname "$0")" && pwd)"
out="$(dirname "$src")"
browser="$(command -v chromium || command -v chromium-browser || command -v google-chrome || true)"
[[ -n "$browser" ]] || { echo "render.sh: chromium or google-chrome is required" >&2; exit 1; }

shot() { # page theme width height output
  : >"$out/$5" # empty first, so a run that writes nothing is caught below
  "$browser" --headless=new --disable-gpu --hide-scrollbars --allow-file-access-from-files \
    --force-device-scale-factor=1 --window-size="$3,$4" --virtual-time-budget=2000 \
    --screenshot="$out/$5" "file://$src/$1#$2" >/dev/null 2>&1
  [[ -s "$out/$5" ]] || { echo "render.sh: $5 was not written" >&2; exit 1; }
  echo "rendered $5"
}

shot cover.html dark 1280 400 cover-dark.png
shot cover.html light 1280 400 cover-light.png
shot social.html dark 1280 640 social-preview.png
shot avatar.html dark 512 512 logo-avatar.png
