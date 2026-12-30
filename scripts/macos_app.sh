#!/usr/bin/env bash
# Copyright (C) 2026 The Suhina contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# Turns a macOS package folder holding the binaries `renandaw`, `renandaw-cli`, `renandaw-plugin-host`
# and `renandaw-lua-runner` into one holding `renanDAW.app`, the desktop app that Finder opens and
# that can be dragged to Applications (docs/releasing.md › Packages, #799). The four binaries go
# into renanDAW.app/Contents/MacOS, side by side, so the programs still find the plug-in host and
# the Lua runner next to themselves; `renandaw-cli` in the package folder is a link to the one in
# the app.
#
# The bundle is signed ad hoc (no identity): Apple silicon runs only signed code, and a bundle
# whose parts are signed together opens after the usual warning about an unidentified developer
# instead of being called damaged. Real signing and notarisation come with M8 (ROADMAP).
#
# The app's icon is made from assets/brand/renandaw-icon.png at each size macOS asks for. The same
# icon marks `.renandaw` files, a type the bundle declares (UTExportedTypeDeclarations) and opens
# (CFBundleDocumentTypes): Finder hands a double-clicked project to renanDAW as an Apple event,
# which crates/mac-open receives (docs/decisions/0042-installers.md).
#
# Usage: scripts/macos_app.sh <package-folder> <version>
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <package-folder> <version>" >&2
  exit 2
fi
package=$1
version=$2
# CFBundleShortVersionString takes up to three numbers only: 0.0.1 of 0.0.1-nightly.20261020+4a2be43.
# The whole version stays in --version and Help › About renanDAW.
short=${version%%[-+]*}

if [[ -z "$package" || ! -d "$package" || -e "$package/renanDAW.app" || -L "$package/renanDAW.app" ]]; then
  echo "Use a fresh package folder without an existing renanDAW.app" >&2
  exit 1
fi
work=$(mktemp -d "$package/.bundle.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
app="$work/renanDAW.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
for bin in renandaw renandaw-cli renandaw-plugin-host renandaw-lua-runner; do
  if [[ ! -s "$package/$bin" || ! -f "$package/$bin" || -L "$package/$bin" ]]; then
    echo "Missing or invalid package input: $bin" >&2
    exit 1
  fi
  cp "$package/$bin" "$app/Contents/MacOS/$bin"
done
# The Faust libraries the plug-in host imports (docs/spec/faust-devices.md). They sit in
# Contents/Resources, not Contents/MacOS: the signature covers them as data, and a folder of text
# files beside the signed executables is not a place for them.
cp -R "$(dirname "$0")/../third_party/faust-libraries" "$app/Contents/Resources/faust"

icon="$(dirname "$0")/../assets/brand/renandaw-icon.png"
iconset="$work/renanDAW.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -s format png -z "$size" "$size" "$icon" --out "$iconset/icon_${size}x${size}.png" > /dev/null
  double=$((size * 2))
  sips -s format png -z "$double" "$double" "$icon" --out "$iconset/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil --convert icns --output "$app/Contents/Resources/renanDAW.icns" "$iconset"

# renanDAW › About renanDAW is macOS's own panel: the icon, the name, CFBundleShortVersionString and
# NSHumanReadableCopyright, with this file between them. It carries the whole version, as Help ›
# About renanDAW does (docs/spec/about.md).
cat > "$app/Contents/Resources/Credits.html" <<EOF
<p style="text-align: center; font-family: -apple-system, sans-serif; font-size: 11px">Version $version<br>GPL-3.0-or-later, free software</p>
EOF

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>en</string>
	<key>CFBundleDocumentTypes</key>
	<array>
		<dict>
			<key>CFBundleTypeName</key>
			<string>renanDAW Project</string>
			<key>CFBundleTypeRole</key>
			<string>Editor</string>
			<key>CFBundleTypeIconFile</key>
			<string>renanDAW</string>
			<key>LSHandlerRank</key>
			<string>Owner</string>
			<key>LSItemContentTypes</key>
			<array>
				<string>io.github.renanrmsantos14.renanDAW.project</string>
			</array>
		</dict>
	</array>
	<key>CFBundleDisplayName</key>
	<string>renanDAW</string>
	<key>CFBundleExecutable</key>
	<string>renandaw</string>
	<key>CFBundleIconFile</key>
	<string>renanDAW</string>
	<key>CFBundleIdentifier</key>
	<string>io.github.renanrmsantos14.renanDAW</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>renanDAW</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$short</string>
	<key>CFBundleVersion</key>
	<string>$short</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.music</string>
	<key>LSMinimumSystemVersion</key>
	<string>${MACOSX_DEPLOYMENT_TARGET:-11.0}</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSHumanReadableCopyright</key>
	<string>© 2026 The Suhina contributors. GPL-3.0-or-later, free software.</string>
	<key>NSMicrophoneUsageDescription</key>
	<string>renanDAW records and monitors the audio inputs of its tracks.</string>
	<key>UTExportedTypeDeclarations</key>
	<array>
		<dict>
			<key>UTTypeIdentifier</key>
			<string>io.github.renanrmsantos14.renanDAW.project</string>
			<key>UTTypeDescription</key>
			<string>renanDAW Project</string>
			<key>UTTypeConformsTo</key>
			<array>
				<string>public.data</string>
				<string>public.content</string>
			</array>
			<key>UTTypeIconFile</key>
			<string>renanDAW</string>
			<key>UTTypeTagSpecification</key>
			<dict>
				<key>public.filename-extension</key>
				<array>
					<string>renandaw</string>
				</array>
			</dict>
		</dict>
	</array>
</dict>
</plist>
EOF
plutil -lint "$app/Contents/Info.plist"

# Inside out: the helpers first, then the bundle, whose signature covers Info.plist and the app's
# own executable.
codesign --force --sign - \
  "$app/Contents/MacOS/renandaw-cli" "$app/Contents/MacOS/renandaw-plugin-host" \
  "$app/Contents/MacOS/renandaw-lua-runner"
codesign --force --sign - "$app"
codesign --verify --strict --verbose=2 "$app"

# Only retire the loose binaries once a verified bundle is in place.
ln -s renanDAW.app/Contents/MacOS/renandaw-cli "$work/renandaw-cli"
mv "$app" "$package/renanDAW.app"
mv -f "$work/renandaw-cli" "$package/renandaw-cli"
rm "$package/renandaw" "$package/renandaw-plugin-host" "$package/renandaw-lua-runner"
