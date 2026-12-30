#!/usr/bin/env bash
# Copyright (C) 2026 The Suhina contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# Makes renanDAW's Linux installers from the Linux package folder (docs/releasing.md › Installers,
# docs/decisions/0042-installers.md › 5):
#
#   renandaw_<name>_amd64.deb          for Debian and Ubuntu (apt install ./renandaw_…deb)
#   renanDAW-<name>-x86_64.AppImage    one file that runs where it is
#   renanDAW-<name>-x86_64.flatpak     a Flatpak bundle (flatpak install ./renanDAW-…flatpak)
#
# All three hold the same tree: the four programs side by side in lib/renandaw (they find each
# other there), `renandaw` and `renandaw-cli` linked into bin, the desktop entry, the AppStream
# metadata, the `.renandaw` file type and renanDAW's icon at every size, all named after the app id
# io.github.renanrmsantos14.renanDAW, which is also the window's app id on Linux.
#
# The deb and the Flatpak carry a `package-manager` file beside the programs: renanDAW's updater
# does not replace those installs, and a newer package is installed by hand. The AppImage updates
# itself.
#
# Needs dpkg-deb, flatpak-builder with the runtime the manifest names installed, and two pinned
# AppImage tools given by path: APPIMAGETOOL (appimagetool) and APPIMAGE_RUNTIME (the type 2
# runtime the AppImage starts with), which the release workflow downloads and checks.
#
# Usage: scripts/linux_packages.sh <package-folder> <version> <name> <out-folder>
#   <version> is the build's version (0.1.0-rc.1, 0.0.1-nightly.20261013+a15ad35), <name> the
#   name part of the files: the version, or `nightly` for the nightly.
set -euo pipefail

if [ "$#" -ne 4 ]; then
  echo "usage: $0 <package-folder> <version> <name> <out-folder>" >&2
  exit 2
fi
package=$1
version=$2
name=$3
out=$4
: "${APPIMAGETOOL:?APPIMAGETOOL names appimagetool}"
: "${APPIMAGE_RUNTIME:?APPIMAGE_RUNTIME names the AppImage runtime}"

repo=$(cd "$(dirname "$0")/.." && pwd)
id=io.github.renanrmsantos14.renanDAW
programs=(renandaw renandaw-cli renandaw-plugin-host renandaw-lua-runner)
mkdir -p "$out"
out=$(cd "$out" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The tree all three install, under usr/.
root=$work/root
lib=$root/usr/lib/renandaw
mkdir -p "$lib" "$root/usr/bin"
for program in "${programs[@]}"; do
  install -m 755 "$package/$program" "$lib/$program"
done
# The Faust libraries the host imports, beside the host (docs/spec/faust-devices.md).
cp -R "$package/faust" "$lib/faust"
ln -s ../lib/renandaw/renandaw "$root/usr/bin/renandaw"
ln -s ../lib/renandaw/renandaw-cli "$root/usr/bin/renandaw-cli"
install -D -m 644 "$repo/packaging/linux/$id.desktop" "$root/usr/share/applications/$id.desktop"
install -D -m 644 "$repo/packaging/linux/$id.xml" "$root/usr/share/mime/packages/$id.xml"
mkdir -p "$root/usr/share/metainfo"
sed -e "s/@VERSION@/$version/" -e "s/@DATE@/$(date -u +%Y-%m-%d)/" \
  "$repo/packaging/linux/$id.metainfo.xml" > "$root/usr/share/metainfo/$id.metainfo.xml"
for size in 16 24 32 48 64 128 256 512; do
  install -D -m 644 "$repo/assets/brand/icons/renandaw-$size.png" \
    "$root/usr/share/icons/hicolor/${size}x${size}/apps/$id.png"
done
docs=$root/usr/share/doc/renandaw
mkdir -p "$docs"
for file in LICENSE NOTICE README.md ATTRIBUTION.md LICENSE-APACHE LICENSE-signalsmith.txt; do
  install -m 644 "$package/$file" "$docs/$file"
done

# The deb. Its version has `~` where renanDAW's has `-`, so a release candidate sorts before its
# release (0.1.0~rc.1 < 0.1.0) and the version needs no Debian revision.
deb=$work/deb
mkdir -p "$deb"
cp -a "$root/." "$deb/"
echo deb > "$deb/usr/lib/renandaw/package-manager"
cat > "$deb/usr/share/doc/renandaw/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: renanDAW
Source: https://github.com/renanrmsantos14/renanDAW

Files: *
Copyright: 2026 The Suhina contributors
License: GPL-3.0-or-later
 The whole text is in /usr/share/doc/renandaw/LICENSE, and the notices of the code ported from other
 projects are in NOTICE and ATTRIBUTION.md beside it.
EOF
mkdir -p "$deb/DEBIAN"
cat > "$deb/DEBIAN/control" <<EOF
Package: renandaw
Version: ${version//-/\~}
Architecture: amd64
Maintainer: The Suhina contributors <https://github.com/renanrmsantos14/renanDAW/issues>
Installed-Size: $(du -sk "$deb/usr" | cut -f1)
Depends: libc6 (>= 2.35), libasound2 | libasound2t64
Recommends: libgl1, libvulkan1, libx11-6, libxcursor1, libxi6, libxkbcommon-x11-0, libwayland-client0
Section: sound
Priority: optional
Homepage: https://github.com/renanrmsantos14/renanDAW
Description: clip-launching digital audio workstation
 renanDAW is a free, open-source digital audio workstation built around launching
 clips: tracks of audio and MIDI clips, scenes that start them together, and an
 arrangement. It hosts CLAP and VST3 plug-ins in processes of their own.
EOF
dpkg-deb --root-owner-group -Zxz --build "$deb" "$out/renandaw_${name}_amd64.deb"

# The AppImage. AppRun starts the app, or the CLI when the AppImage is started through a link
# named renandaw-cli (the runtime passes the name it was started by in ARGV0).
appdir=$work/renanDAW.AppDir
mkdir -p "$appdir"
cp -a "$root/." "$appdir/"
cat > "$appdir/AppRun" <<'EOF'
#!/bin/sh
here=$(dirname "$(readlink -f "$0")")
case "${ARGV0##*/}" in
  renandaw-cli*) exec "$here/usr/lib/renandaw/renandaw-cli" "$@" ;;
esac
exec "$here/usr/lib/renandaw/renandaw" "$@"
EOF
chmod 755 "$appdir/AppRun"
cp "$root/usr/share/applications/$id.desktop" "$appdir/$id.desktop"
cp "$repo/assets/brand/icons/renandaw-256.png" "$appdir/$id.png"
ln -s "$id.png" "$appdir/.DirIcon"
# appimagetool is itself an AppImage: unpacked and run, since the runner has no FUSE.
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGETOOL" --no-appstream --runtime-file "$APPIMAGE_RUNTIME" \
  "$appdir" "$out/renanDAW-$name-x86_64.AppImage"

# The Flatpak: the manifest beside a copy of the tree as `files`, built into a repository and
# bundled from it. The bundle names Flathub as where its runtime comes from.
flat=$work/flatpak
mkdir -p "$flat/files"
cp "$repo/packaging/flatpak/$id.yml" "$flat/"
cp -a "$root/." "$flat/files/"
echo Flatpak > "$flat/files/usr/lib/renandaw/package-manager"
(
  cd "$flat"
  flatpak-builder --user --force-clean --disable-rofiles-fuse --repo=repo build "$id.yml"
  flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    repo "$out/renanDAW-$name-x86_64.flatpak" "$id"
)

ls -l "$out"
