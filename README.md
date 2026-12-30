<p align="center">
  <img src="assets/readme/banner.webp" alt="Umber, great paintings as your wallpaper" width="100%" />
</p>

<p align="center">
  Hangs great paintings on your desktop, in 4K.
  <br />
  Umber is small, free, and open source. No account, no ads.
</p>

<p align="center">
  <a href="#windows"><img src="assets/readme/windows.svg" alt="Download for Windows" height="48" /></a>
  &nbsp;
  <a href="#mac"><img src="assets/readme/mac.svg" alt="Download for Mac" height="48" /></a>
  &nbsp;
  <a href="#linux"><img src="assets/readme/linux.svg" alt="Download for Linux" height="48" /></a>
</p>

<p align="center">
  <img src="assets/readme/paintings.webp" alt="The paintings in the window of Umber" width="100%" />
</p>

## Install

### Windows

[Most PCs (x64)](https://github.com/jasperdevs/umber/releases/latest/download/Umber-Setup-x64.exe), or [Arm64](https://github.com/jasperdevs/umber/releases/latest/download/Umber-Setup-arm64.exe). There is also a zip that you only unpack: [x64](https://github.com/jasperdevs/umber/releases/latest/download/Umber-Windows-x64.zip), [Arm64](https://github.com/jasperdevs/umber/releases/latest/download/Umber-Windows-arm64.zip).

For Windows 11, and Windows 10 from version 1809. Umber has no certificate, so Windows may say that it protected your PC. Choose **More info**, then **Run anyway**.

### Mac

[Every Mac, Apple silicon and Intel](https://github.com/jasperdevs/umber/releases/latest/download/Umber-Mac.dmg)

For macOS 12 and newer. Open the file and drag Umber into Applications. It isn't signed by Apple, so macOS blocks it the first time. Open **System Settings**, then **Privacy & Security**, and choose **Open Anyway**.

### Linux

For Debian, Ubuntu, Mint, and others like them: [x64](https://github.com/jasperdevs/umber/releases/latest/download/Umber-Linux-x64.deb), [Arm64](https://github.com/jasperdevs/umber/releases/latest/download/Umber-Linux-arm64.deb)

For all others from 2022 or later: [x64](https://github.com/jasperdevs/umber/releases/latest/download/Umber-Linux-x64.tar.gz), [Arm64](https://github.com/jasperdevs/umber/releases/latest/download/Umber-Linux-arm64.tar.gz). Unpack it and run `./install.sh`. It needs no admin rights.

## What it does

- **989 paintings.** From Bruegel to Van Gogh, each cut to fill a wide screen. [The whole list](PAINTINGS.md), with museums and scans.
- **Real 4K, small files.** Every painting is 3840 x 2160 and about 1.6 MB. Only the ones you see are downloaded, and Umber keeps at most 500 MB of them unless you change that.
- **Changes when you like.** From every minute to every week, or only when you say so. Shuffled, by painter, or by year.
- **Fade, or just a cut.** Also through black, slide, wipe, and circle, from 0.3 to 10 seconds.
- **Dim.** Takes light away from all paintings, up to 90%, so that your icons and your eyes have it easier. The night can have a dim of its own, from sunset to sunrise or at times you choose.
- **The name on the wallpaper.** Title, painter and year, if you want them. You choose the corner, the font, the size, and how dim they are.
- **A break from it.** One click hangs the wallpaper of Windows or your Mac, and one more brings the painting back.
- **Only what you like.** Favorites, dark ones, light ones, or only the sea. Hide a painting and it never comes back.
- **More than one screen.** A different painting on each, or the same on all.
- **Stays out of the way.** It waits while a game or a film fills the screen. On Windows it can also close between paintings, so that nothing of it runs until the next one is due.

<p align="center">
  <img src="assets/readme/look.webp" alt="The page where you choose the transition and the dimming" width="100%" />
</p>

## In the terminal too

Everything the window does has a command.

```bash
umber next
umber show "starry night"
umber settings transition cut
umber settings dim 30
umber settings label on
umber away
umber back
umber settings every 1h
umber list monet --json
```

`umber help` has them all.

## Questions

**Does it need the internet?** For each painting once. It always has the next one ready, and without a connection it goes on with those it has. To have all of them on your computer, choose **Keep them all** on the General page. That is about 1.6 GB.

**What does it send?** Nothing about you. It downloads paintings from GitHub, and asks GitHub if there is a new version when you press the button for it. To know when the sun sets, it asks Windows roughly where you are, or goes by your time zone. That stays on your computer.

**Which Linux desktops work?** GNOME, KDE Plasma, Cinnamon, MATE, and Xfce. Also small ones with X11, such as i3 and Openbox. Hyprland and Sway need `awww` or `swaybg`. Where the desktop has no place for icons next to the clock, use the window or the commands.

**Do all transitions work everywhere?** On Windows, on a Mac, and on small Linux desktops with X11. GNOME, KDE Plasma, Cinnamon, MATE, and Xfce change the picture themselves: some fade, others cut.

**The window doesn't open.** It needs a graphics driver with OpenGL 2. Nearly every computer has one, but some virtual machines don't. The icon next to the clock and the commands work without it.

**Can I have my old wallpaper back?** Yes. Open **General** and choose **Hang it**, or run `umber restore`. For the one that came with Windows or your Mac, choose **Show it**, or run `umber away`. **Back to Umber** brings the painting back.

## Uninstall

Hang your old wallpaper again first, with `umber restore` or on the General page. The Windows uninstaller does that for you.

- **Windows**: Settings, Apps, Umber, Uninstall. With the zip, run `umber quit` and delete the folder.
- **Mac**: quit Umber, then drag it from Applications to the Trash.
- **Linux**: `sudo apt remove umber`, or `./install.sh remove`.

## Build from source

You need [Rust](https://rustup.rs) 1.92 or newer.

```bash
git clone https://github.com/jasperdevs/umber
cd umber
cargo run --release
```

`pack/pack.sh` makes the packages. The scripts in `tools` found and cut the paintings.

## Help

Ask a question or report a bug in the [Issues](https://github.com/jasperdevs/umber/issues).

## License

Umber is under the [GNU General Public License, version 3](LICENSE). What others made is in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). The paintings are in the public domain.

From the maker of [OddSnap](https://github.com/jasperdevs/odd-snap).
