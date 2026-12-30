# Decisions

Each entry says what was chosen and why. [goals.md](goals.md) states the acceptance criteria; [parity.md](parity.md) lists what each reference API does on each platform. The three items this file opened with — the NSH version, the library choice, the platforms in scope — are decided below.

## NSH 0.12.0 is the pinned version

This repo's brief names no NSH version; its research notes defer to the SuperNSH set's, which pinned `0.4.0` when this library started. The library stays on the released crate: it started on `nsh-core = "0.4.0"`, the version SuperNSH/biometrics pinned, and moved to `nsh-core = "0.5.0"` from crates.io, the version CI installs, with the SuperNSH set on 2026-11-11, then to the 0.5.1 bug-fix release (no API changes) on 2026-11-16, then to 0.6.0 on 2026-11-18, to 0.7.1 on 2026-11-25, to 0.8.0 on 2026-12-02, to 0.8.1 on 2026-12-05, to 0.9.0 on 2026-12-09, to 0.10.0 on 2026-12-18, and to 0.10.1 on 2026-12-18. Nothing here needs the unreleased `main` branch: the reads need no manifest key and no permission — `utsname`, `NSProcessInfo` and `NSBundle` on Apple, `android.os.Build` and the package manager on Android, an `HKLM` registry read on Windows, the DMI files under `/sys` on Linux, UA-CH in the browser. The `ios.infoPlist` trouble biometrics hit does not apply.

## os_info 3 for Windows and Linux, native APIs for the rest

- OS version on Windows and Linux: os_info 3. Its `Version` arrives parsed (`Semantic`, `Rolling`, `Custom`, `Unknown`), and both bridges convert through `from_os_info` in `info.rs`. On Linux it runs `lsb_release` first, so the read leaves the engine thread and is bounded.
- OS version on macOS and iOS: `NSProcessInfo.operatingSystemVersion`. It works on any thread, unlike `UIDevice`, which failed every call because NSH polls native futures off the main thread. It also starts no subprocess, so a sandboxed Mac app needs nothing extra.
- Model on every platform: the platform's own API.
- The device-info crate is rejected: nothing verified its OS version field.

## Six platforms in scope, and what each reports

| Platform | Model | OS version | App info |
|---|---|---|---|
| iOS | `utsname.machine`, raw; no name | `NSProcessInfo`: "major.minor", the patch appended only when nonzero | `NSBundle`, store from the receipt |
| Android | `Build.MODEL`, raw; no name | `SDK_INT` in `major`, 0 in `minor`, `RELEASE` as the full string | the package manager, installer and current signing certificate |
| macOS | sysctl `hw.model`; `product-name` from IORegistry on Apple silicon | `NSProcessInfo`: "major.minor.patch" | `NSBundle`, store from the receipt, signature from Security |
| Windows | the registry's machine product name | os_info | the version resource, the Authenticode certificate, the package's signature kind |
| Linux | the DMI product name, else the device tree's `model` | os_info | NSH's metadata, and `flatpak` or `snap` |
| web | UA-CH `model` where served | UA-CH `platformVersion`, else the user agent | NSH's metadata |

Any other target compiles the unsupported backend: every query resolves `ERR_DEVICE_INFO_NOT_AVAILABLE`, and `supported_os` is `None`. `os` cannot say so, because NSH's `Os` has no "unknown" variant. It names Linux for a non-Apple target and iOS for another Apple one.

## The layout is the one biometrics uses

The library package is the workspace root `Cargo.toml`, with `[workspace] exclude = ["examples"]`; the Rust sources are in `src/` under `[lib] name = "nsh_device_info"`, and the TypeScript module is `tsx/`. Copied from SuperNSH/biometrics and wake-lock, so the SuperNSH set reads as one.

## Raw identifiers; no marketing-name table

`Model.identifier` is the hardware string exactly as the platform reports it. `Model.name` is filled only when the OS itself holds a marketing name, which is the case on Apple silicon Macs. iOS has [no public API](https://developer.apple.com/documentation/uikit/uidevice/model) for one. Android's `Settings.Global.DEVICE_NAME` is the name the user can change and can hold a person's name, so it is not read. A bundled table would be stale the day a new device ships, so there is none. Missing data is `None`, never an error.

## Reads are never cached

device_info_plus documents each cached answer as "This information does not change from call to call. Cache it." and package_info_plus keeps the first `fromPlatform` answer in a static. An OS update changes the version while the app runs, so the premise fails here: every call reads the backend again. `MockBackend` counts reads, so the tests see the re-read.

## Two error codes, and no more

- `ERR_DEVICE_INFO_NOT_AVAILABLE` — the target has no source for the answer.
- `ERR_DEVICE_INFO_BACKEND` — the source exists and the read failed.

That is every failure the library can meet. There are no arguments to refuse (no invalid-argument code), no system prompt to dismiss (no cancel code) and nothing slow enough to time out — each call is one platform read. The same two codes and the same English messages appear on the TypeScript side; the Rust error also carries the platform status when the platform reports one.

## NSH's metadata fills what the platform lacks

NSH exposes the app's `nsh.json` to both languages: `appInfo()` in JavaScript and `nsh_core::element::app_info()` in Rust. Both sides merge it with the platform answer by the same rules (`src/platform/app_rules.rs`, `tsx/build.ts`):

- The platform has no source: the metadata is the answer.
- A field the platform left empty comes from the metadata.
- In a development build the app runs inside NSH's host, whose bundle says nothing about the app, so name, version and build come from the metadata.
- On Windows the package name is the app's id. An exe file name is not an identity.
- A failed read stays a failure.

The Rust accessor panics outside NSH's reactive runtime, so the crate asks it only on the engine thread.

## Versions

Each direct dependency is the newest stable release confirmed on crates.io at implementation time; `Cargo.toml` is the record. The lines the code needs: nsh-core 0.12.0, thiserror 2, os_info 3 on Windows and Linux, tokio 1 on Linux, objc2 0.6, objc2-foundation 0.3 and libc on Apple, jni 0.22 and ndk-context 0.1 on Android, windows 0.62 on Windows, web-sys 0.3 / js-sys 0.3 / wasm-bindgen 0.2 / wasm-bindgen-futures 0.4 on wasm — 0.4, not 0.2, because the futures crate's 0.2 series is unbuildable here (0.2.22 predates `JsFuture` and hard-depends on js-sys 0.2 / futures 0.1), and 0.4 is the lockstep series of the wasm-bindgen 0.2 / js-sys 0.3 pins. web-sys itself ships only `Navigator` and `Window`: its UA-CH types are gated behind `--cfg=web_sys_unstable_apis`, which no NSH build passes, so `platform/web.rs` reaches `navigator.userAgentData` through js-sys `Reflect`.

## References

Cloned read-only into `.refs/` on 2026-11-09. All five succeeded; no substitute was needed.

| Repo | Canonical URL | Cloned at |
|---|---|---|
| SuperNSH/biometrics | https://github.com/SuperNSH/biometrics | `fe622d8` |
| nsh | https://github.com/longbridge/nsh | `5fbac32` (0.4.0) |
| os_info | https://github.com/stanislav-tkach/os_info | `485b848` (3.15.0) |
| plus_plugins | https://github.com/fluttercommunity/plus_plugins | `907994b` (device_info_plus 13.3.0, package_info_plus 10.2.2) |
| react-native-device-info | https://github.com/react-native-device-info/react-native-device-info | `06a9ed6` (15.0.2) |
