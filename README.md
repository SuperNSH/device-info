# nsh-device-info

Device model, OS version and app version for [Native Shell](https://nsh.dev) apps, in Rust and in TSX. The field names follow Flutter's [`device_info_plus`](https://pub.dev/packages/device_info_plus) and [`package_info_plus`](https://pub.dev/packages/package_info_plus).

What it does:

- Reports the hardware model identifier exactly as the platform gives it, with no bundled marketing-name table.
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

Needs NSH 0.11.0 or later.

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
nsh-device-info = "0.4"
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

On web and desktop Linux the Rust crate has no app bundle to read, so `appInfo()` rejects with `ERR_DEVICE_INFO_NOT_AVAILABLE`; `rustBackend()` then fills name, id, version and build from the runtime's own build metadata. A backend failure is never hidden by that fallback. `memoryBackend()` from `nsh-device-info/memory` is the test double, with the same seeded values and read counters as `MockBackend`.

`examples/demo` is a complete app that shows all three answers and refreshes them. `examples/tsx-app` holds the TSX example and `nsh test` suite, and `examples/rust-app` holds the Rust example and headless test.

## Platforms

| Platform | Model | OS version | App info |
|---|---|---|---|
| iOS | `utsname.machine`, raw | `UIDevice.systemVersion` | `NSBundle`: display name, bundle id, short version, build |
| Android | `Build.MODEL`, raw | `SDK_INT` in `major` and `RELEASE` in `full` | the package manager: label, package, `versionName`, `versionCode`, installer and signing digest |
| macOS | sysctl `hw.model`, raw | os_info | `NSBundle`, as on iOS |
| Windows | the firmware's `SystemProductName` registry value, raw | os_info | the exe's version resource (`FileVersion`) |
| Linux | the DMI product name, or the device tree's `model` on ARM boards | os_info | not in the crate; the TSX package answers from the runtime's build metadata |
| Web | UA-CH `model` where the browser serves it | UA-CH `platformVersion`, else a best-effort user-agent parse | not in the crate; the TSX package answers from the runtime's build metadata |

The Apple, Android and web bridges are compiled and linted for their targets in CI. Their inline helper tests run on the host where they can; what the real APIs return is the platform's behavior, and no CI runner has executed those bridges on a device, simulator or browser. [docs/parity.md](docs/parity.md) tracks the evidence.

## Layout

- `src/`: the Rust crate and native module — facade, errors, mock backend, and the platform bridges under `src/platform/`.
- `tsx/`: the TypeScript API — `index.ts`, `errors.ts`, `types.ts`, `backend.ts`, `build.ts`, `rust.ts`, `memory.ts`.
- `tests/`: Rust integration tests (`facade.rs`, `errors.rs`).
- `examples/demo/`: NSH demo app packaged for all nine targets.
- `examples/tsx-app/`: TSX example and pure `nsh test` suite.
- `examples/rust-app/`: Rust example and `nsh_testing::Headless` test.
- `docs/`: `brief.md`, `goals.md`, `decisions.md`, `parity.md`.

## What CI does, and what it does not

CI runs on every push to `master` and on pull requests:

- **Format**: `cargo fmt --all -- --check` for the root crate and `examples/rust-app`.
- **Rust** on Linux, macOS and Windows: Clippy with `-D warnings` over all targets and the test suite for `nsh-device-info` and `examples/rust-app`.
- **Package**: `scripts/publish-crates.sh verify` and `scripts/check-nsh-add.sh`, which installs the packaged `.crate` into a fresh TSX app with `nsh add --path` and checks all three exports.
- **Cross-check** for iOS, the iOS simulator, Android and wasm: Clippy for each target, which compiles each platform's code. The two iOS targets run in the macOS Rust job.
- **TypeScript**: `nsh check`, `nsh build` with no warnings, and `nsh test` in `examples/tsx-app`, plus `nsh check` in `examples/demo`.
- **Demo**, on `master` only (or manual dispatch with `demo: true`): NSH 0.11.0 is installed with its official installer, `examples/demo` is packaged for macOS, Linux and Windows (x86_64 and arm64), the iOS simulator, Android and web, and the `latest` release is replaced with those nine builds. The six that need no Mac are published first; the Apple ones follow.
- **Pages**, on `master` only: the demo's web build is deployed to GitHub Pages at https://supernsh.github.io/device-info/.

CI does **not** execute the Apple, Android or web bridges on a device, simulator or browser. It compiles them for their targets and runs the inline helpers that do not need the platform. [docs/parity.md](docs/parity.md) tracks the evidence.

## Development

Nothing builds on a developer's machine. Compile, test and package in CI, and read the results with `gh run`. `cargo fmt` is the only local command the repo expects.

## License

MIT, as in [LICENSE](LICENSE).
