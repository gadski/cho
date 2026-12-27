#!/bin/bash
# Draws the pictures for the window of cho.dmg from window.html. Run it after you change that file.
# It needs Chrome, and `npm --prefix ui ci` for the fonts.
set -euo pipefail
cd "$(dirname "$0")"
chrome=${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}
draw() { # file, page, scale
  "$chrome" --headless --hide-scrollbars --window-size=660,470 --force-device-scale-factor="$3" \
    --allow-file-access-from-files --screenshot="$PWD/$1" "file://$PWD/window.html#$2"
}
draw window.png "" 1
draw window@2x.png "" 2
draw window-signed.png signed 1
draw window-signed@2x.png signed 2
