#!/bin/sh
# Puts Umber into your own folder, without admin rights.   ./install.sh          ./install.sh remove
set -e
here=$(cd "$(dirname "$0")" && pwd)
share=${XDG_DATA_HOME:-$HOME/.local/share}
bin=$HOME/.local/bin
if [ "$1" = remove ]; then
    [ -x "$bin/umber" ] && { "$bin/umber" restore || true; "$bin/umber" quit || true; }
    rm -f "$bin/umber" "$share/applications/umber.desktop" "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/umber.desktop"
    for f in "$share"/icons/hicolor/*/apps/umber*; do [ -e "$f" ] && rm -f "$f"; done
    echo "Umber is gone. Your settings are in ${XDG_CONFIG_HOME:-$HOME/.config}/umber, and the paintings in ${XDG_CACHE_HOME:-$HOME/.cache}/umber."
    exit
fi
mkdir -p "$bin" "$share/applications" "$share/icons"
install -m 755 "$here/umber" "$bin/umber"
cp -r "$here/icons/hicolor" "$share/icons/"
sed "s|^Exec=umber|Exec=\"$bin/umber\"|" "$here/umber.desktop" > "$share/applications/umber.desktop"
echo "Umber is in your app menu now. In a terminal it is $bin/umber"
