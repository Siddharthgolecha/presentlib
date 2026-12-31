#!/usr/bin/env bash
# Run on a Mac with Developer ID certificates and a notarytool keychain profile.
set -euo pipefail
cd "$(dirname "$0")/.."
target=$(rustc -vV | sed -n 's/^host: //p')
binary="target/$target/release/presentlib"
package="target/dist/presentlib-$target.pkg"
: "${MAC_APP_IDENTITY:?}" "${MAC_INSTALLER_IDENTITY:?}" "${NOTARY_PROFILE:?}"
codesign --force --timestamp --options runtime --sign "$MAC_APP_IDENTITY" "$binary"
codesign --verify --strict "$binary"
bash scripts/package-installers.sh
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
productsign --sign "$MAC_INSTALLER_IDENTITY" "$package" "$stage/signed.pkg"
xcrun notarytool submit "$stage/signed.pkg" --keychain-profile "$NOTARY_PROFILE" --wait
xcrun stapler staple "$stage/signed.pkg"
xcrun stapler validate "$stage/signed.pkg"
spctl --assess --type install "$stage/signed.pkg"
cp "$stage/signed.pkg" "$package"
