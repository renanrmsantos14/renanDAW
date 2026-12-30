#!/usr/bin/env bash
# Copyright (C) 2026 The Suhina contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# Puts the four built programs and what ships beside them in one new folder.
# Usage: scripts/package.sh BUILT_FOLDER PACKAGE_FOLDER [.exe]
set -euo pipefail

built=$1
package=$2
suffix=${3:-}

if [ -e "$package" ]; then
  echo "error: $package exists already" >&2
  exit 1
fi
mkdir -p "$package"
for program in renandaw renandaw-cli renandaw-plugin-host renandaw-lua-runner; do
  cp "$built/$program$suffix" "$package/"
done
cp -R third_party/faust-libraries "$package/faust"
cp -R demo "$package/demo"
cp LICENSE NOTICE README.md ATTRIBUTION.md devices/fm-synth/LICENSE-APACHE \
  crates/stretch/LICENSE-signalsmith.txt "$package/"
