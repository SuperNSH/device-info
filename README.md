# nsh-device-info

Device model, OS version and app version for [Native Shell](https://nsh.dev) apps, in Rust and in TSX. The field names follow Flutter's [`device_info_plus`](https://pub.dev/packages/device_info_plus) and [`package_info_plus`](https://pub.dev/packages/package_info_plus).

What it does:

- Reports the hardware model identifier exactly as the platform gives it, and a model name where the OS has one. No bundled marketing-name table.
- Reports the OS version as `major`, `minor` and a `full` string, so a Linux `Custom` or `Rolling` version keeps its text.
- Reports the app's name, package name, version and build number, plus the build signature and installer store where the platform serves them.
- Reads the backend on every call: an OS update while the app runs is visible to the next call.
- Fails with one of two stable codes, `ERR_DEVICE_INFO_NOT_AVAILABLE` or `ERR_DEVICE_INFO_BACKEND`.

`docs/parity.md` lists each reference field and what it does here. `docs/decisions.md` says why each choice was made.

## Install

In the app's directory:

```sh
nsh add nsh-device-info
```

Needs NSH 0.12.0 or later.

The TSX imports are `nsh-device-info`, `nsh-device-info/rust` and `nsh-device-info/memory`.

## Try the demo

The demo in `examples/demo` reads the device model, the OS version and the app info through `rustBackend()`. Open it on the web at https://supernsh.github.io/device-info/, or download a build of the latest `master`:

| Platform | Download |
|---|---|
| macOS (Apple silicon) | [device-info-demo-macos-arm64.zip](https://github.com/SuperNSH/device-info/releases/latest/download/device-info-demo-macos-arm64.zip) |
| macOS (Intel) | [device-info-demo-macos-x86_64.zip](https://github.com/SuperNSH/device-info/releases/latest/download/device-info-demo-macos-x86_64.zip) |
| Linux x86_64 | [device-info-demo-linux-x86_64.tar.gz](https://github.com/SuperNSH/device-info/releases/latest/download/device-info-demo-linux-x86_64.tar.gz) |
| Linux arm64 | [device-info-demo-linux-arm64.tar.gz](https://github.com/SuperNSH/device-info/releases/latest/download/device-info-demo-linux-arm64.tar.gz) |
| Windows x86_64 | [device-info-demo-windows-x86_64.zip](https://github.com/SuperNSH/device-info/releases/latest/download/device-info-demo-windows-x86_64.zip) |
| Windows arm64 | [device-info-demo-windows-arm64.zip](https://github.com/SuperNSH/device-info/releases/latest/download/device-info-demo-windows-arm64.zip) |
| iOS simulator | [device-info-demo-ios-simulator.zip](https://github.com/SuperNSH/device-info/releases/latest/download/device-info-demo-ios-simulator.zip) |
| Android (arm64) | [device-info-demo-android.apk](https://github.com/SuperNSH/device-info/releases/latest/download/device-info-demo-android.apk) |
| Web (static site) | [device-info-demo-web.tar.gz](https://github.com/SuperNSH/device-info/releases/latest/download/device-info-demo-web.tar.gz) |

- **macOS:** the app is signed ad hoc, not notarized, and needs macOS 14 or later. Clear the browser quarantine before opening it: `xattr -dr com.apple.quarantine <the unzipped .app>`.
- **iOS simulator:** an arm64 simulator build, so it needs Xcode with an iOS simulator runtime on an Apple silicon Mac. Unzip and install it on a booted simulator with `xcrun simctl install booted <the unzipped .app>`, or drag the `.app` onto the simulator window.

## Install and use it in Rust

Add the crate to `Cargo.toml`:

```toml
[dependencies]
nsh-device-info = "0.6"
```

```rust
use nsh_device_info::{AppInfo, DeviceInfo, DeviceInfoError, Model, OsVersion};

async fn answers(info: &DeviceInfo) -> Result<(Model, OsVersion, AppInfo), DeviceInfoError> {
    let hardware = info.device_model().await?;
    let system = info.os_version().await?;
    let app = info.app_info().await?;
    Ok((hardware, system, app))
}
```

Match on `error.code()` for the two cases: `ERR_DEVICE_INFO_NOT_AVAILABLE` when the target has no source for the answer, and `ERR_DEVICE_INFO_BACKEND` when the read itself failed. `error.status()` carries the platform's status where it reports one. Missing fields inside an answer are `None`, not an error.

For tests, `MockBackend` counts reads and lets a test seed values or coded failures, then `DeviceInfo::with_backend(Arc::new(mock))` swaps it in.

## Install and use it in TSX

After `nsh add nsh-device-info`, import as below. From a local checkout instead, add a path dependency in the app's `nsh.json`:

```json
{
  "name": "My app",
  "id": "com.example.app",
  "version": "0.1.0",
  "build": 1,
  "entry": "App.tsx",
  "dependencies": {
    "nsh-device-info": { "path": "path/to/device-info" }
  }
}
```

```tsx
import { DeviceInfo } from "nsh-device-info";
import { rustBackend } from "nsh-device-info/rust";

const info = new DeviceInfo(rustBackend());
const hardware = await info.deviceModel();
const system = await info.osVersion();
const app = await info.appInfo();
```

Where the platform has no record of the app (the web, Linux, and macOS or Windows runs with no bundle or version resource), `app_info()` in Rust and `appInfo()` in TSX both answer with NSH's own metadata: the name, id, version and build from `nsh.json`. A backend failure is never hidden by that fallback. A Rust app gets the metadata only on the engine thread, so call `app_info()` from the app's own tasks, not from a thread you started. `memoryBackend()` from `nsh-device-info/memory` is the test double, with the same seeded values and read counters as `MockBackend`.

`examples/demo` is a complete app that shows all three answers and refreshes them. `examples/tsx-app` holds the TSX example and `nsh test` suite, and `examples/rust-app` holds the Rust example and headless test.

## Platforms

| Platform | Model identifier | OS version | App info |
|---|---|---|---|
| iOS | `utsname.machine`, raw | `NSProcessInfo.operatingSystemVersion` | `NSBundle`: display name, bundle id, short version, build |
| Android | `Build.MODEL`, raw | `SDK_INT` in `major` and `RELEASE` in `full` | the package manager: label, package, `versionName`, `versionCode` |
| macOS | sysctl `hw.model`, raw | `NSProcessInfo.operatingSystemVersion` | `NSBundle`, as on iOS |
| Windows | the firmware's `SystemProductName` registry value, raw | os_info | the exe's version resource: `ProductVersion`, and the build from `FileVersion`; the package name is the app's id from `nsh.json` |
| Linux | the DMI product name, or the device tree's `model` on ARM boards | os_info | NSH's metadata |
| Web | UA-CH `model` where the browser serves it | UA-CH `platformVersion`, else a best-effort user-agent parse | NSH's metadata |

In a development build (`nsh run`, `nsh dev`, `nsh test`) the app runs inside NSH's host, so the name, version and build number come from `nsh.json`.

### Model name, signature and installer store

| Platform | `name` | `buildSignature` | `installerStore` |
|---|---|---|---|
| iOS | `null`: [no public API](https://developer.apple.com/documentation/uikit/uidevice/model) | `null`: [reading your own signature is macOS only](https://developer.apple.com/documentation/security/seccodecopysigninginformation(_:_:_:)) | `com.apple` (App Store), `com.apple.testflight`, `com.apple.simulator`; `null` for development and ad hoc builds |
| Android | `null`: `Build` has no marketing name | SHA-256 of the current signing certificate, upper-case hex | the package that installed the app, such as `com.android.vending` |
| macOS | the registry's `product-name` on Apple silicon; `null` on Intel, which has none | SHA-256 of the signing certificate; `null` for unsigned and ad hoc builds | `com.apple` (Mac App Store), `com.apple.testflight`; else `null` |
| Windows | `null`: the firmware gives only the product name in `identifier` | SHA-256 of the exe's Authenticode certificate; `null` when unsigned | `Store`, `Developer`, `Enterprise` or `System` for [a packaged app](https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.packagesignaturekind); `null` for a plain exe |
| Linux | `null` | `null`: [ELF has no executable signature](https://refspecs.linuxfoundation.org/elf/elf.pdf) | `flatpak` or `snap`; else `null` |
| Web | `null` | `null` | `null` |

The crate does not read the name a user gave their device ([`Settings.Global.DEVICE_NAME`](https://developer.android.com/reference/android/provider/Settings.Global#DEVICE_NAME) on Android). It can hold a person's name.

### The web's version numbers differ

A browser does not give the native numbers.

- Chromium on Windows reports `platformVersion`, not the Windows version: [13 or more is Windows 11, 1 to 10 is Windows 10](https://learn.microsoft.com/en-us/microsoft-edge/web-platform/how-to-detect-win11).
- Chromium on Linux reports an empty `platformVersion`, so all three fields are zero or `null`.
- Safari and Firefox have no UA-CH, and their user agents [freeze the OS version](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/User-agent_reduction), for example macOS 10.15 and Windows 10.0 on newer systems.

## Layout

- `src/`: the Rust crate and native module — facade, errors, mock backend, and the platform bridges under `src/platform/`.
- `tsx/`: the TypeScript API — `index.ts`, `errors.ts`, `types.ts`, `backend.ts`, `build.ts`, `rust.ts`, `memory.ts`.
- `tests/`: Rust integration tests (`facade.rs`, `errors.rs`, `real.rs`).
- `examples/demo/`: NSH demo app packaged for all nine targets.
- `examples/device-check/`: the app CI runs on every platform to check the real backend.
- `examples/tsx-app/`: TSX example and pure `nsh test` suite.
- `examples/rust-app/`: Rust example and `nsh_testing::Headless` test.
- `docs/`: `brief.md`, `goals.md`, `decisions.md`, `parity.md`.

## What CI does, and what it does not

CI runs on every push to `master` and on pull requests:

- **Format**: `cargo fmt --all -- --check` for the root crate and `examples/rust-app`.
- **Rust** on Linux, macOS and Windows: Clippy with `-D warnings` over all targets and the tests for `nsh-device-info` and `examples/rust-app`. `tests/real.rs` reads the runner's own model and OS version.
- **Device**: `examples/device-check` opens with the real backend and its values are checked, on Linux, macOS, Windows and headless Chrome. The Windows job also packages the app and reads the packaged exe's version.
- **iOS simulator**: the crate's tests and the same app check.
- **Android emulator**, API 27 and 34: the crate's tests and the same app check. The signing digest is compared with what `apksigner` reports.
- **Package**: `scripts/publish-crates.sh verify` and `scripts/check-nsh-add.sh`, which installs the packaged `.crate` into a fresh TSX app with `nsh add --path` and checks all three exports.
- **Cross-check** for Android and wasm, and for iOS in the macOS Rust job: Clippy over all targets.
- **TypeScript**: `nsh check`, `nsh build` with no warnings, and `nsh test` in `examples/tsx-app`, plus `nsh check` in `examples/demo`.
- **Demo**, on `master` only (or manual dispatch with `demo: true`): NSH 0.12.0 is installed with its official installer, `examples/demo` is packaged for macOS, Linux and Windows (x86_64 and arm64), the iOS simulator, Android and web, and the `latest` release is replaced with those nine builds. The six that need no Mac are published first; the Apple ones follow.
- **Pages**, on `master` only: the demo's web build is deployed to GitHub Pages at https://supernsh.github.io/device-info/.

Builds and passes tests in CI. Not yet tried on a real device. A simulator, an emulator and hosted runners do not prove what a real phone reports, or the store values of an app installed from a store, a Flatpak, a Snap or an MSIX package. [docs/parity.md](docs/parity.md) tracks the evidence.

## Development

Nothing builds on a developer's machine. Compile, test and package in CI, and read the results with `gh run`. `cargo fmt` is the only local command the repo expects.

## License

MIT, as in [LICENSE](LICENSE).
