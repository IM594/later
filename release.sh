#!/bin/bash
# Makes the packages people download out of what the checks have built: the Mac app is signed, notarized and put in a disk image. Publishes nothing.
# LATER_SIGNING is a folder with the certificate `developer-id.p12`, the `password` that opens it, the notarization key `notary.p8`,
# and `settings`: notary_key and notary_issuer.
set -euo pipefail
cd "$(dirname "$0")"
. "${LATER_SIGNING:?set it to the folder with the signing keys}/settings"
[ -z "$(git status --porcelain)" ] || { echo "later: commit first, a package must match a commit" >&2; exit 1; }
run="${GITHUB_RUN_ID:-$(gh run list --workflow check.yml --commit "$(git rev-parse HEAD)" --status success --limit 1 --json databaseId --jq '.[0].databaseId // empty')}"
[ -n "$run" ] || { echo "later: no successful check for this commit" >&2; exit 1; }

rm -rf build
trap 'rm -rf build/disk build/found build/home' EXIT
gh run download "$run" --name macos-26 --name ubuntu-22.04 --name windows-2025 --dir build/found
mkdir -p build/disk build/home/Library/Preferences
# A keychain only the commands below can see, so it never mixes with the keychains of other projects.
keychain="$PWD/build/home/signing.keychain-db"; opener="$(uuidgen)"
apart() { HOME="$PWD/build/home" "$@"; }
apart security create-keychain -p "$opener" "$keychain"
apart security set-keychain-settings "$keychain"
apart security unlock-keychain -p "$opener" "$keychain"
apart security import "$LATER_SIGNING/developer-id.p12" -k "$keychain" -P "$(cat "$LATER_SIGNING/password")" -T /usr/bin/codesign > /dev/null
apart security set-key-partition-list -S apple-tool:,apple: -s -k "$opener" "$keychain" > /dev/null
apart security list-keychains -d user -s "$keychain"
identity="$(apart security find-identity -v -p codesigning "$keychain" | awk '/Developer ID Application/ { print $2; exit }')"
[ -n "$identity" ] || { echo "later: no valid certificate in developer-id.p12" >&2; exit 1; }
sign() { apart codesign --sign "$identity" --force --timestamp "$@"; }
notarize() {
  xcrun notarytool submit "$1" --key "$LATER_SIGNING/notary.p8" --key-id "$notary_key" --issuer "$notary_issuer" --wait --timeout 30m | tee build/home/answer
  grep -q 'status: Accepted' build/home/answer || { echo "later: Apple did not accept $1" >&2; exit 1; }
}

tar -xzf "$(find build/found/macos-26 -name Later.tar.gz)" -C build/disk
find build/found -name '*.deb' -o -name '*.rpm' -o -name '*.exe' | while read -r package; do mv "$package" build/; done
version="$(plutil -extract CFBundleShortVersionString raw build/disk/Later.app/Contents/Info.plist)"
sign --options runtime build/disk/Later.app/Contents/MacOS/later-command
sign --options runtime build/disk/Later.app
# The app carries its own ticket too, so it opens without a network after it has been moved out of the image.
ditto -c -k --keepParent build/disk/Later.app build/home/app.zip
notarize build/home/app.zip
xcrun stapler staple -q build/disk/Later.app
ln -s /Applications build/disk/Applications
image="build/Later-$version.dmg"
hdiutil create -volname Later -srcfolder build/disk -format UDZO -quiet "$image"
sign "$image"
notarize "$image"
xcrun stapler staple -q "$image"
spctl --assess --type open --context context:primary-signature --verbose "$image"
(cd build && shasum -a 256 Later*)
