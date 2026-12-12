#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# One-time setup of the two signing keys, run on the maintainer's computer.
# The private keys stay in ~/.tauri-keys and in the GitHub secrets; only the
# public updater key goes into the repository.
#
#   1. Updater key (desktop automatic updates): TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)
#      and the public key in app/src-tauri/tauri.conf.json.
#   2. Android keystore (APK that can update itself): ANDROID_KEYSTORE_BASE64,
#      ANDROID_KEYSTORE_PASSWORD, ANDROID_KEY_ALIAS, ANDROID_KEY_PASSWORD.
#
# Needs: node/npm (in app/), keytool (JDK), gh (logged in, admin of the repo).
# Usage: scripts/setup-signing.sh [updater|android|all]   (default: all)
# Keep a safe copy of ~/.tauri-keys: without these keys the installed apps can
# no longer update themselves and must be reinstalled by hand.
set -euo pipefail

REPO="napo/ga300lab"
DIR="$HOME/.tauri-keys"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
what="${1:-all}"
mkdir -p "$DIR" && chmod 700 "$DIR"

command -v gh >/dev/null || { echo "gh (GitHub CLI) is needed"; exit 1; }
gh auth status >/dev/null 2>&1 || { echo "Log in first: gh auth login"; exit 1; }

password() { # random password, stored next to the key
  local f="$1"
  [ -f "$f" ] || { openssl rand -base64 24 | tr -d '\n' > "$f"; chmod 600 "$f"; }
  cat "$f"
}

if [ "$what" = all ] || [ "$what" = updater ]; then
  key="$DIR/ga300lab-updater.key"
  pass=$(password "$DIR/ga300lab-updater.password")
  if [ ! -f "$key" ]; then
    # The Tauri CLI comes with the app's npm dependencies.
    [ -x "$ROOT/app/node_modules/.bin/tauri" ] || (cd "$ROOT/app" && npm ci)
    (cd "$ROOT/app" && npx tauri signer generate --ci -w "$key" -p "$pass")
  fi
  gh secret set TAURI_SIGNING_PRIVATE_KEY --repo "$REPO" < "$key"
  printf '%s' "$pass" | gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo "$REPO"
  node -e '
    const fs = require("fs");
    const p = process.argv[1];
    const c = JSON.parse(fs.readFileSync(p, "utf8"));
    c.plugins.updater.pubkey = fs.readFileSync(process.argv[2], "utf8").trim();
    fs.writeFileSync(p, JSON.stringify(c, null, 2) + "\n");
  ' "$ROOT/app/src-tauri/tauri.conf.json" "$key.pub"
  echo "Updater key ready. Commit app/src-tauri/tauri.conf.json (it now has the public key)."
fi

if [ "$what" = all ] || [ "$what" = android ]; then
  command -v keytool >/dev/null || { echo "keytool is needed: install a JDK (e.g. openjdk-17-jdk)"; exit 1; }
  ks="$DIR/ga300lab-android.jks"
  pass=$(password "$DIR/ga300lab-android.password")
  if [ ! -f "$ks" ]; then
    keytool -genkeypair -keystore "$ks" -storetype PKCS12 -alias ga300lab -keyalg RSA -keysize 4096 \
      -validity 10000 -storepass "$pass" -keypass "$pass" -dname "CN=GA300Lab, O=GA300Lab"
  fi
  base64 < "$ks" | tr -d '\n' | gh secret set ANDROID_KEYSTORE_BASE64 --repo "$REPO"
  printf '%s' "$pass" | gh secret set ANDROID_KEYSTORE_PASSWORD --repo "$REPO"
  printf 'ga300lab' | gh secret set ANDROID_KEY_ALIAS --repo "$REPO"
  printf '%s' "$pass" | gh secret set ANDROID_KEY_PASSWORD --repo "$REPO"
  echo "Android keystore ready."
fi
echo "Keys in $DIR: keep a safe copy."
