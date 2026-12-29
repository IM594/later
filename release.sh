#!/bin/bash
# Makes the package Mac users download: both chips, signed, notarized, in a disk image. Publishes nothing.
# GitHub builds the app from this very commit; it is signed here, because the keys never leave this Mac.
# LATER_IDENTITY is the SHA-1 of the signing certificate: every certificate of an account has the same name.
# LATER_NOTARY is a profile stored with `xcrun notarytool store-credentials`.
set -euo pipefail
cd "$(dirname "$0")"
: "${LATER_IDENTITY:?set it to the SHA-1 of the Developer ID Application certificate}" "${LATER_NOTARY:?set it to a notarytool profile}"
[[ "$LATER_IDENTITY" =~ ^[0-9A-Fa-f]{40}$ ]] || { echo "later: LATER_IDENTITY must be a SHA-1, not a name" >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "later: commit first, a package must match a commit" >&2; exit 1; }
run="$(gh run list --workflow check.yml --commit "$(git rev-parse HEAD)" --status success --limit 1 --json databaseId --jq '.[0].databaseId // empty')"
[ -n "$run" ] || { echo "later: no successful check for this commit" >&2; exit 1; }

rm -rf build
gh run download "$run" --name macos-26 --name ubuntu-22.04 --name windows-2025 --dir build/found
mkdir -p build/disk
tar -xzf "$(find build/found/macos-26 -name Later.tar.gz)" -C build/disk
find build/found -name '*.deb' -o -name '*.rpm' -o -name '*.exe' | while read -r package; do mv "$package" build/; done
version="$(plutil -extract CFBundleShortVersionString raw build/disk/Later.app/Contents/Info.plist)"
codesign --sign "$LATER_IDENTITY" --force --options runtime --timestamp build/disk/Later.app
ln -s /Applications build/disk/Applications
image="build/Later-$version.dmg"
hdiutil create -volname Later -srcfolder build/disk -format UDZO -quiet "$image"
codesign --sign "$LATER_IDENTITY" --timestamp "$image"
xcrun notarytool submit "$image" --keychain-profile "$LATER_NOTARY" --wait
xcrun stapler staple "$image"
spctl --assess --type open --context context:primary-signature --verbose "$image"
rm -rf build/disk build/found
(cd build && shasum -a 256 Later*)
