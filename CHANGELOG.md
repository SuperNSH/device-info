# Changelog

## [0.6.1] - 2026-12-30

- Require NSH 0.12.0.

## [0.6.0] - 2026-12-28

### Changed

- Breaking: `os` on a target that is not one of the six supported systems is now Linux, not iOS. The new `supported_os` (`supportedOs` in TSX) tells whether the system is supported.
- Breaking: on Windows, `version` is the product version of the program without the build number, and `packageName` is the app's id from `nsh.json`, not the file name.
- Breaking: development builds (`nsh run`, `nsh dev`, `nsh test`) report the app's own name, version and build number from `nsh.json`, not those of NSH's host.
- In Rust, `app_info` answers from `nsh.json` on Linux, on the web and in unbundled macOS and Windows runs, as TSX does. It must run on one of the app's tasks.
- A field that the platform leaves empty is filled from `nsh.json`. `appInfoWithBuildFallback` also adds the build metadata to a successful answer, and `BuildInfo` has an optional `development`.

### Fixed

- iOS: `os_version` (`osVersion`) answers. It failed with `ERR_DEVICE_INFO_BACKEND` on every call made through NSH.
- iOS and macOS: the version of the system can be read from any thread.
- Linux: the version of the system no longer blocks the app, and fails after 10 seconds.

### Added

- `buildSignature` on Android 9 and later, for signed macOS apps and for signed Windows programs.
- `installerStore` from the App Store receipt on iOS and macOS, from the package on Windows, and `flatpak` or `snap` on Linux.
- `Model.name` holds the product name on Macs with Apple silicon.

### Not available

- `Model.name` on iOS and Android, and `buildSignature` on iOS: these systems have no public way to read them.

## [0.5.0] - 2026-12-27

- Require NSH 0.11.1.

## [0.4.0] - 2026-12-24

- Require NSH 0.11.0.

## [0.3.0] - 2026-12-18

- Require NSH 0.10.1.

## [0.2.0] - 2026-12-09

- Require NSH 0.9.
- CI run [48341496799](https://github.com/SuperNSH/device-info/actions/runs/48341496799) passed every Linux, Windows, Android and web job; with GitHub's macOS runners unavailable, the macOS and iOS jobs' commands passed locally on 2026-12-09.

## [0.1.0] - 2026-11-24

- First release on crates.io.
