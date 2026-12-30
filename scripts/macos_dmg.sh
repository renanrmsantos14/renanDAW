#!/usr/bin/env bash
# Copyright (C) 2026 The Suhina contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# Makes renanDAW's macOS disk image from a package folder that `scripts/macos_app.sh` has turned into
# one holding `renanDAW.app` (docs/releasing.md › Installers). Opened, the image shows renanDAW.app
# beside a link to Applications, so installing is dragging the one onto the other; the licenses
# ride along. The image is compressed (UDZO) and checked with `hdiutil verify`.
#
# The app inside keeps its ad hoc signature: `ditto` copies the bundle with its signature, which
# is verified again in the image's folder before the image is made.
#
# Usage: scripts/macos_dmg.sh <package-folder> <image.dmg>
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <package-folder> <image.dmg>" >&2
  exit 2
fi
package=$1
image=$2

if [ ! -d "$package/renanDAW.app" ]; then
  echo "$package has no renanDAW.app: run scripts/macos_app.sh on it first" >&2
  exit 1
fi

work=$(mktemp -d "$(dirname "$image")/.image.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
stage="$work/renanDAW"
mkdir -p "$stage"
ditto "$package/renanDAW.app" "$stage/renanDAW.app"
codesign --verify --strict --verbose=2 "$stage/renanDAW.app"
ln -s /Applications "$stage/Applications"
for file in LICENSE NOTICE README.md ATTRIBUTION.md LICENSE-APACHE LICENSE-signalsmith.txt; do
  if [ -f "$package/$file" ]; then
    cp "$package/$file" "$stage/"
  fi
done

hdiutil create -volname renanDAW -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$work/new.dmg"
hdiutil verify "$work/new.dmg"
mv -f "$work/new.dmg" "$image"
