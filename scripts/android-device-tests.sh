#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

bin="$ANDROID_NDK_LATEST_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CC_x86_64_linux_android="$bin/x86_64-linux-android26-clang"
export AR_x86_64_linux_android="$bin/llvm-ar"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$bin/x86_64-linux-android26-clang"
export CARGO_TARGET_X86_64_LINUX_ANDROID_RUNNER="$PWD/scripts/adb-runner.sh"
cargo test -p nsh-device-info --target x86_64-linux-android --all-features --no-fail-fast

cd examples/device-check
log="$RUNNER_TEMP/device.log"
nsh test --target android tests 2>&1 | tee "$log"

apk=$(adb shell pm path com.longbridge.nsh.host | head -n 1 | tr -d '\r' | sed 's/^package://')
adb pull "$apk" "$RUNNER_TEMP/host.apk"
apksigner=$(ls "$ANDROID_HOME"/build-tools/*/apksigner | sort -V | tail -n 1)
expected=$("$apksigner" verify --print-certs "$RUNNER_TEMP/host.apk" | grep -i 'certificate SHA-256 digest' | head -n 1 | awk '{print $NF}' | tr a-f A-F)
[ -n "$expected" ]
grep -F "\"buildSignature\":\"$expected\"" "$log"
