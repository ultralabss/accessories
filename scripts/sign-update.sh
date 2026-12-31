#!/bin/sh
# Makes update.txt for a release: scripts/sign-update.sh <UltraAccessories.exe> <version> <notes.json> <key.pem> <update.txt>
# notes.json is {"sk": ["…"], "en": ["…"]}, a sentence for each novelty. The key never belongs into this repository.
# See docs/RELEASE.md. Needs openssl 3 and jq.
set -eu
exe=$1 version=$2 notes=$3 key=$4 out=$5
echo "$version" | grep -Eqx '[0-9]+\.[0-9]+\.[0-9]+' || { echo "version must look like 53.0.0" >&2; exit 1; }
[ "$(basename "$exe")" = UltraAccessories.exe ] || { echo "the file must be named UltraAccessories.exe" >&2; exit 1; }
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
jq -cj --arg v "$version" --arg sha "$(sha256sum "$exe" | cut -d' ' -f1)" --argjson size "$(wc -c < "$exe")" \
  '{version: $v, url: "https://github.com/ultralabss/accessories/releases/download/v\($v)/UltraAccessories.exe", size: $size, sha256: $sha, sk: (.sk // []), en: (.en // [])}' \
  "$notes" > "$dir/body"
{ echo "Ultra Accessories update"; cat "$dir/body"; } > "$dir/signed"
openssl pkeyutl -sign -rawin -inkey "$key" -in "$dir/signed" -out "$dir/signature"
{ od -An -v -tx1 "$dir/signature" | tr -d ' \n'; echo; cat "$dir/body"; } > "$out"
# The key must be one the program trusts, or nobody could install this version.
public=$(openssl pkey -in "$key" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')
grep -qix "$public" "${KEYS:-$(dirname "$0")/../platforms/windows/settings/update.keys}" || { rm -f "$out"; echo "the public key $public is not in update.keys" >&2; exit 1; }
