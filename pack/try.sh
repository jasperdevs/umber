#!/usr/bin/env bash
# Installs the package from dist/, uses it as a person would, and takes pictures of the screen.   Only for a test computer: it changes the wallpaper.
set -uo pipefail
cd "$(dirname "$0")/.."; mkdir -p pictures; bad=0
ok() { date +%T; if [ "$1" = 0 ]; then echo "ok      $2"; else echo "FAILED  $2"; bad=1; fi; }
os=$(uname -s)
command -v timeout > /dev/null || timeout() { shift; "$@"; }
shot() {
    case $os in
    Darwin) screencapture -x "pictures/$1.png" ;;
    Linux) import -window root "pictures/$1.png" ;;
    *) powershell -NoProfile -Command "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1; \$b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; \$i=New-Object Drawing.Bitmap \$b.Width,\$b.Height; [Drawing.Graphics]::FromImage(\$i).CopyFromScreen(0,0,0,0,\$i.Size); \$i.Save('pictures/$1.png')" ;;
    esac
}
case $os in
Darwin)
    hdiutil attach -quiet -nobrowse dist/Umber-Mac.dmg; rm -rf /Applications/Umber.app; cp -R /Volumes/Umber/Umber.app /Applications/; hdiutil detach -quiet /Volumes/Umber
    umber=/Applications/Umber.app/Contents/MacOS/umber; lipo -info $umber; startup=$HOME/Library/LaunchAgents/io.github.jasperdevs.umber.plist ;;
Linux)
    sudo dpkg -i dist/*.deb; ok $? "the deb installs"; umber=umber; startup=$HOME/.config/autostart/umber.desktop
    desktop-file-validate /usr/share/applications/umber.desktop; ok $? "the menu entry is valid" ;;
*)
    MSYS2_ARG_CONV_EXCL='*' ./dist/Umber-Setup-*.exe /VERYSILENT /SUPPRESSMSGBOXES /LOG=setup.log; ok $? "the installer works"
    umber="$LOCALAPPDATA/Programs/Umber/umber.com"; startup= ;;
esac
running() { case $os in MINGW*|MSYS*) tasklist | grep -i '^umber.exe' ;; *) ps ax -o pid=,rss=,time=,args= | grep '[u]mber background' ;; esac; }
"$umber" --version; ok $? "it says its version"
[ "$("$umber" list | wc -l)" -ge 100 ]; ok $? "it lists 100 paintings or more"
shot 0-before
"${umber%.com}" background > background.log 2>&1 &
sleep 4
"$umber" settings startup on; ok $? "start with the computer"
"$umber" next; ok $? "the first painting"
"$umber" now; ok $? "it knows what is on the wall"
running; ok $? "it stays in the background"
sleep 4; shot 1-first
before=$("$umber" now); "$umber" settings transition fade; "$umber" next; ok $? "the next one"; sleep 4; shot 2-next
[ "$before" != "$("$umber" now)" ]; ok $? "it is another one"
"$umber" settings dim 90; ok $? "dim 90"; sleep 4; shot 3-dim; "$umber" settings dim 0
"$umber" previous; ok $? "back"; [ "$before" = "$("$umber" now)" ]; ok $? "the same as before"
"$umber" pause && "$umber" resume; ok $? "pause and resume"
if [ -n "$startup" ]; then [ -f "$startup" ]; ok $? "the startup file is there"; cat "$startup"; else reg query 'HKCU\Software\Microsoft\Windows\CurrentVersion\Run' -v Umber; ok $? "the startup entry is there"; fi
if [ $os = Darwin ]; then plutil -lint "$startup"; ok $? "macOS can read it"; fi
sleep 30; echo "After 30 idle seconds:"; running
if [ $os = Linux ]; then grep -E "^(Rss|Pss|Anonymous)" /proc/$(pgrep -f "umber background" | head -1)/smaps_rollup; fi
for page in wall paintings look; do
    UMBER_PAGE=$page UMBER_PICTURE=pictures/window-$page.jpg timeout 60 "${umber%.com}" open > /dev/null 2>window.log || true
    for i in $(seq 20); do [ -s pictures/window-$page.jpg ] && break; sleep 1; done
    # The Windows test computers have no graphics driver.
    if grep -q "requires opengl" window.log; then echo "skipped the window, $page: no OpenGL here"; else [ -s pictures/window-$page.jpg ]; ok $? "the window, $page"; cat window.log; fi
done
if [ -z "$startup" ]; then
    "$umber" settings every 1m; "$umber" settings between close; ok $? "it may close between paintings"
    before=$("$umber" now); sleep 20; ! running; ok $? "nothing runs between paintings"
    for i in $(seq 60); do [ "$before" != "$("$umber" now)" ] && break; sleep 2; done
    [ "$before" != "$("$umber" now)" ]; ok $? "Windows started it for the next one"
    "$umber" settings between stay; sleep 3; running; ok $? "it stays again"; "$umber" settings every 30m
fi
"$umber" restore; r=$?; if [ $os != Linux ]; then ok $r "the old wallpaper is back"; sleep 3; shot 4-restored; fi
"$umber" settings startup off
if [ -n "$startup" ]; then [ ! -f "$startup" ]; ok $? "the startup file is gone"; fi
"$umber" quit; ok $? "quit"; sleep 2; ! running; ok $? "nothing is left running"
if [ -z "$startup" ]; then [ -z "$(powershell -NoProfile -Command "Get-ScheduledTask 'Umber *' -ErrorAction SilentlyContinue")" ]; ok $? "no start is left behind"; fi
case $os in
MINGW*|MSYS*) MSYS2_ARG_CONV_EXCL='*' "$LOCALAPPDATA/Programs/Umber/unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES; sleep 8; [ ! -e "$LOCALAPPDATA/Programs/Umber/umber.exe" ]; ok $? "it uninstalls" ;;
Linux) sudo dpkg -r umber; ok $? "it uninstalls"; mkdir t; tar -C t -xzf dist/*.tar.gz; t/Umber/install.sh; ~/.local/bin/umber --version; ok $? "the tar.gz installs"; t/Umber/install.sh remove; [ ! -e ~/.local/bin/umber ]; ok $? "and goes away" ;;
esac
cat background.log; exit $bad
