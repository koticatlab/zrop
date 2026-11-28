#!/usr/bin/env bash
# Build a signed, notarized zrop .dmg for macOS.
#
#   scripts/release-macos.sh
#
# Needs, on this Mac:
# - A "Developer ID Application" certificate in the login keychain. The
#   first one found is used; set APPLE_SIGNING_IDENTITY to pick another.
# - Notary credentials saved once in the keychain (they never go in the
#   repository):
#       xcrun notarytool store-credentials zrop-notary \
#           --apple-id <your Apple ID> --team-id <your team ID>
#   (it asks for an app-specific password), or with an App Store Connect
#   API key (--key, --key-id, --issuer). Set NOTARY_PROFILE to use another
#   profile name. Without credentials the .dmg is built and signed but not
#   notarized, and the script says so.
#
# Output: src-tauri/target/release/bundle/dmg/zrop_<version>_<arch>.dmg, where
# <version> drops a zero patch (1.0.0 -> 1.0).

set -euo pipefail

cd "$(dirname "$0")/.."
PROFILE="${NOTARY_PROFILE:-zrop-notary}"

step() { printf '\n==> %s\n' "$*"; }
fail() { printf 'error: %s\n' "$*" >&2; exit 1; }

# 1. Signing identity, from the keychain unless given.
if [[ -z "${APPLE_SIGNING_IDENTITY:-}" ]]; then
  APPLE_SIGNING_IDENTITY="$(security find-identity -v -p codesigning \
    | sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -n 1)"
fi
[[ -n "$APPLE_SIGNING_IDENTITY" ]] || fail "no \"Developer ID Application\" certificate in the keychain"
export APPLE_SIGNING_IDENTITY
step "Signing with: $APPLE_SIGNING_IDENTITY"

# The version people see: tauri.conf.json's semver without a zero patch
# (1.0.0 -> 1.0, 1.0.1 -> 1.0.1). Info.plist must show the same.
SEMVER="$(node -p "require('./src-tauri/tauri.conf.json').version")"
VERSION="$(node -p "const [a,b,c]=process.argv[1].split('.'); c==='0' ? a+'.'+b : process.argv[1]" "$SEMVER")"
PLIST_VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' src-tauri/Info.plist)"
[[ "$PLIST_VERSION" == "$VERSION" ]] \
  || fail "src-tauri/Info.plist shows $PLIST_VERSION but tauri.conf.json is $SEMVER (expected $VERSION)"
step "Version $VERSION"

# 2. Checks first: never ship something that fails them.
step "Checks"
npm run build >/dev/null
(cd src-tauri && cargo fmt --check && cargo clippy --all-targets --quiet -- -D warnings && cargo test --quiet)

# 3. Build and sign the .app and .dmg (hardened runtime is Tauri's default).
step "Build"
npm run tauri build -- --bundles app,dmg

BUNDLE="src-tauri/target/release/bundle"
APP="$BUNDLE/macos/zrop.app"
BUILT="$(ls -t "$BUNDLE"/dmg/zrop_"$SEMVER"_*.dmg | head -n 1)"
[[ -d "$APP" && -f "$BUILT" ]] || fail "build output not found"
# Name the installer with the version people see (zrop_1.0_aarch64.dmg).
# Renaming does not touch the signature, which covers the contents.
DMG="${BUILT/zrop_${SEMVER}_/zrop_${VERSION}_}"
[[ "$BUILT" == "$DMG" ]] || mv -f "$BUILT" "$DMG"
[[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")" == "$VERSION" ]] \
  || fail "the built app does not show version $VERSION"

step "Verify the app's signature"
codesign --verify --deep --strict --verbose=2 "$APP"

# 4. Notarize and staple, if notary credentials are set up.
if xcrun notarytool history --keychain-profile "$PROFILE" >/dev/null 2>&1; then
  step "Notarize (this can take a few minutes)"
  xcrun notarytool submit "$DMG" --keychain-profile "$PROFILE" --wait
  xcrun stapler staple "$DMG"
  step "Gatekeeper check"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"
  printf '\nDone: %s (signed, notarized, stapled)\n' "$DMG"
else
  printf '\nBuilt and signed, NOT notarized: %s\n' "$DMG"
  printf 'Set up notary credentials once (see the top of this script), then run it again.\n'
fi
