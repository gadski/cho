# The window that opens with cho.dmg, for dmgbuild (https://dmgbuild.readthedocs.io).
# Use: dmgbuild -s src-tauri/dmg/window.py -D app=<cho.app> [-D signed=true] cho cho.dmg
import os

here = "src-tauri/dmg"
signed = defines.get("signed") == "true"

files = [defines["app"]]
symlinks = {"Applications": "/Applications"}
# No hide_extensions: it writes a mark on cho.app that breaks its signature.
icon = "src-tauri/icons/icon.icns"

# dmgbuild joins the picture with its @2x version for Retina screens.
background = os.path.join(here, "window-signed.png" if signed else "window.png")
# The picture is 660 by 470. The rest of the height is the title bar.
window_rect = ((200, 160), (660, 502))
icon_size = 112
text_size = 13
icon_locations = {"cho.app": (175, 124), "Applications": (485, 124)}
