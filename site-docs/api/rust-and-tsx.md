---
title: Rust & TSX API
summary: Public exports of nsh-device-info in both languages.
---

## Rust exports (`nsh_device_info`)

- **Service:** `DeviceInfo` with `new`, `with_backend`, `os`, `supported_os`, `device_model`, `os_version` and `app_info`.
- **Answers:** `Model`, `OsVersion`, `AppInfo`.
- **Errors:** `DeviceInfoError` (`new`, `with_status`, `kind`, `code`, `status`), `ErrorKind` (`code`, `message`).
- **Backends and tests:** `Backend`, `BackendFuture`, `MockBackend`.
- **TSX bridge:** `NativeDeviceInfo`, `NativeModel`, `NativeOsVersion`, `NativeAppInfo`.

## TSX exports (`"nsh-device-info"`)

- **Service:** `DeviceInfo`, built with an optional backend, with `os`, `supportedOs`, `deviceModel`, `osVersion` and `appInfo`.
- **Types:** `Model`, `OsVersion`, `AppInfo`, `Os`, `DeviceInfoBackend`.
- **Errors:** `DeviceInfoError`, `DeviceInfoErrorCode`, `deviceInfoError`, `asDeviceInfoError`.
- **Backends:** `rustBackend` (the default), `memoryBackend` with `MemoryBackend` and `MemoryDeviceInfoConfig`.
- **Build metadata helpers:** `appInfoFromBuild`, `appInfoWithBuildFallback`, `BuildInfo`.

`os` names the closest of the six platforms on any target. `supported_os` / `supportedOs` returns `None` / `null` on a Rust target that is none of the six. A TSX app only runs on the six, so there it always matches `os`.

## Subpaths

- `nsh-device-info/rust`: `rustBackend`.
- `nsh-device-info/memory`: `memoryBackend`.

Sources: [tsx/index.ts](https://github.com/SuperNSH/device-info/blob/master/tsx/index.ts) and [src/lib.rs](https://github.com/SuperNSH/device-info/blob/master/src/lib.rs).
