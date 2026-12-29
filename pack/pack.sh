#!/usr/bin/env bash
# Builds and packages Umber for the system this runs on.   pack/pack.sh        writes to dist/
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p dist
case "$(uname -s)" in
Darwin)
    export MACOSX_DEPLOYMENT_TARGET=12.0
    for t in aarch64-apple-darwin x86_64-apple-darwin; do rustup target add $t; cargo build --release --locked --bin umber --target $t; done
    rm -rf target/mac; app=target/mac/Umber.app; mkdir -p $app/Contents/MacOS $app/Contents/Resources
    lipo -create -output $app/Contents/MacOS/umber target/{aarch64,x86_64}-apple-darwin/release/umber
    sed "s/@VERSION@/$version/" pack/mac/Info.plist > $app/Contents/Info.plist
    cp pack/mac/umber.icns $app/Contents/Resources/; cp LICENSE THIRD-PARTY-NOTICES.md $app/Contents/Resources/
    codesign --force --sign - $app; codesign --verify --strict $app
    ln -s /Applications target/mac/Applications
    for try in 1 2 3 4 5; do hdiutil create -quiet -volname Umber -srcfolder target/mac -ov -format ULFO dist/Umber-Mac.dmg && break; sleep 5; done
    test -f dist/Umber-Mac.dmg ;;
Linux)
    cargo build --release --locked --bin umber
    case "$(uname -m)" in x86_64) arch=x64 deb=amd64 ;; *) arch=arm64 deb=arm64 ;; esac
    root=target/linux; rm -rf $root; mkdir -p $root/Umber/icons/hicolor
    for d in pack/linux/icons/*/; do s=$(basename "$d"); mkdir -p $root/Umber/icons/hicolor/$s/apps; cp "$d"* $root/Umber/icons/hicolor/$s/apps/; done
    cp target/release/umber pack/linux/umber.desktop pack/linux/install.sh LICENSE THIRD-PARTY-NOTICES.md $root/Umber/; chmod 755 $root/Umber/umber $root/Umber/install.sh
    tar -C $root --owner=0 --group=0 -czf dist/Umber-Linux-$arch.tar.gz Umber
    p=$root/deb; mkdir -p $p/DEBIAN $p/usr/bin $p/usr/share/{applications,icons,doc/umber}
    cp target/release/umber $p/usr/bin/; cp pack/linux/umber.desktop $p/usr/share/applications/; cp -r $root/Umber/icons/hicolor $p/usr/share/icons/; cp LICENSE THIRD-PARTY-NOTICES.md $p/usr/share/doc/umber/
    chmod -R u=rwX,go=rX $p; chmod 755 $p/usr/bin/umber
    printf 'Package: umber\nVersion: %s\nArchitecture: %s\nMaintainer: jasperdevs <244442316+jasperdevs@users.noreply.github.com>\nSection: utils\nPriority: optional\nInstalled-Size: %s\nDepends: libc6 (>= 2.35)\nRecommends: libgl1, libegl1, libxkbcommon0, libxkbcommon-x11-0, libxcursor1, libxi6\nHomepage: https://github.com/jasperdevs/umber\nDescription: Great paintings as your wallpaper, in 4K\n' "$version" $deb "$(du -sk $p/usr | cut -f1)" > $p/DEBIAN/control
    dpkg-deb --build --root-owner-group $p dist/Umber-Linux-$arch.deb ;;
*)
    cargo build --release --locked
    case "$(rustc -vV | sed -n 's/^host: //p')" in aarch64*) arch=arm64 ;; *) arch=x64 ;; esac
    out=target/windows/Umber; rm -rf target/windows; mkdir -p $out
    cp target/release/umber.exe $out/; cp target/release/umber-cli.exe $out/umber.com; cp LICENSE THIRD-PARTY-NOTICES.md $out/
    iscc=$(command -v iscc || ls "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" "$LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe" 2>/dev/null | head -1)
    MSYS2_ARG_CONV_EXCL='*' "$iscc" /Q "/DVersion=$version" "/DArch=$arch" pack/windows.iss
    (cd target/windows && powershell -NoProfile -Command "Compress-Archive -Force Umber ../../dist/Umber-Windows-$arch.zip") ;;
esac
ls -l dist
