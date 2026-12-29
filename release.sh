#!/bin/bash
# Makes the package Mac users download: both chips, signed, notarized, in a disk image. Publishes nothing.
# GitHub builds the app from this very commit; it is signed here, because the keys never leave this Mac.
# LATER_SIGNING is a folder with `signing.keychain-db`, the `password` that opens it, the notarization key `notary.p8`,
# and `settings`: identity (SHA-1 of the certificate, as every certificate of an account has the same name), notary_key and notary_issuer.
set -euo pipefail
cd "$(dirname "$0")"
. "${LATER_SIGNING:?set it to the folder with the signing keys}/settings"
[ -z "$(git status --porcelain)" ] || { echo "later: commit first, a package must match a commit" >&2; exit 1; }
run="$(gh run list --workflow check.yml --commit "$(git rev-parse HEAD)" --status success --limit 1 --json databaseId --jq '.[0].databaseId // empty')"
[ -n "$run" ] || { echo "later: no successful check for this commit" >&2; exit 1; }

rm -rf build
gh run download "$run" --name macos-26 --name ubuntu-22.04 --name windows-2025 --dir build/found
mkdir -p build/disk build/home/Library/Preferences
# Seen only by the commands below, so the keychains of other projects never mix with this one.
sign() { HOME="$PWD/build/home" codesign --sign "$identity" --force --timestamp "$@"; }
notarize() { xcrun notarytool submit "$1" --key "$LATER_SIGNING/notary.p8" --key-id "$notary_key" --issuer "$notary_issuer" --wait --timeout 30m; }
HOME="$PWD/build/home" security list-keychains -d user -s "$LATER_SIGNING/signing.keychain-db"
security unlock-keychain -p "$(cat "$LATER_SIGNING/password")" "$LATER_SIGNING/signing.keychain-db"
tar -xzf "$(find build/found/macos-26 -name Later.tar.gz)" -C build/disk
find build/found -name '*.deb' -o -name '*.rpm' -o -name '*.exe' | while read -r package; do mv "$package" build/; done
version="$(plutil -extract CFBundleShortVersionString raw build/disk/Later.app/Contents/Info.plist)"
sign --options runtime build/disk/Later.app
# The app carries its own ticket too, so it opens without a network after it has been moved out of the image.
ditto -c -k --keepParent build/disk/Later.app build/app.zip
notarize build/app.zip
xcrun stapler staple -q build/disk/Later.app
rm build/app.zip
ln -s /Applications build/disk/Applications
image="build/Later-$version.dmg"
hdiutil create -volname Later -srcfolder build/disk -format UDZO -quiet "$image"
sign "$image"
notarize "$image"
xcrun stapler staple -q "$image"
spctl --assess --type open --context context:primary-signature --verbose "$image"
rm -rf build/disk build/found build/home
(cd build && shasum -a 256 Later*)
