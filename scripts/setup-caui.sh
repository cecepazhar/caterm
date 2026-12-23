#!/usr/bin/env bash
# Clones and builds the CAUI design system next to this repo, where frontend/package.json expects it
# (`file:../../caui`). For CI and clean clones; an existing checkout is left alone.
set -euo pipefail

# Raise this commit deliberately: it decides what the released app is built from.
CAUI_COMMIT=ebecdf0832a46fd370d7de194aed2cc1e1f5083c

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CAUI_DIR="$ROOT_DIR/../caui"

if [[ -e "$CAUI_DIR" ]]; then
  echo "==> $CAUI_DIR already exists, leaving it as it is"
  exit 0
fi

# autocrlf=false: CAUI's token check compares files byte for byte and fails on CRLF.
git clone -q -c core.autocrlf=false https://github.com/cecepazhar/caui.git "$CAUI_DIR"
cd "$CAUI_DIR"
git checkout -q "$CAUI_COMMIT"
npm ci --no-audit --no-fund
npm run package
