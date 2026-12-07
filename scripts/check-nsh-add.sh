#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(cargo metadata --no-deps --format-version 1 | jq -er '.packages[] | select(.name == "nsh-device-info") | .version')
package=$PWD/target/package/nsh-device-info-$version
if [ ! -d "$package" ]; then
  [ -f "$package.crate" ] || { echo "missing $package.crate; run scripts/publish-crates.sh verify first" >&2; exit 1; }
  tar xzf "$package.crate" -C target/package
fi

app=$(mktemp -d)
trap 'rm -rf "$app"' EXIT
cd "$app"
echo '{ "name": "consumer", "id": "dev.supernsh.consumer", "entry": "App.tsx" }' > nsh.json
cat > App.tsx <<'TSX'
import { mount, Text } from "nsh";
import { DeviceInfo } from "nsh-device-info";
import { memoryBackend } from "nsh-device-info/memory";
import { rustBackend } from "nsh-device-info/rust";

const info = new DeviceInfo(memoryBackend());
const label = `${typeof info.deviceModel}:${typeof rustBackend}`;

mount(() => <Text>{label}</Text>);
TSX
nsh init .
nsh add --path "$package"
nsh check
grep -q 'deviceModel(): Promise<NativeModel>' .nsh/types/nsh-device-info/native.d.ts
grep -q 'osVersion(): Promise<NativeOsVersion>' .nsh/types/nsh-device-info/native.d.ts
grep -q 'appInfo(): Promise<NativeAppInfo>' .nsh/types/nsh-device-info/native.d.ts
nsh build
sed -i.bak 's/rustBackend/rustBackendd/g' App.tsx
if nsh check > check.log 2>&1; then echo "nsh check accepted a misspelled import" >&2; exit 1; fi
grep -q "rustBackendd" check.log
