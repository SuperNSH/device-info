---
title: Overview & Installation
summary: Read the device model, OS version and app version in Native Shell apps, from Rust and TSX.
---

## What it is

`nsh-device-info` answers three questions: what hardware is this, which OS version is it running, and what is this app's version. The field names follow Flutter's `device_info_plus` and `package_info_plus`.

The model is the platform's own identifier. There is no table that turns it into a marketing name. Every call reads again, with no cache.

## Installation

```bash
# TSX
nsh add nsh-device-info

# Rust
cargo add nsh-device-info
```

TSX imports come from `nsh-device-info`, `nsh-device-info/rust` and `nsh-device-info/memory`.

## Quick start

```tsx
import { signal, Text, View } from "nsh";
import { asDeviceInfoError, DeviceInfo } from "nsh-device-info";

const info = new DeviceInfo();
const summary = signal("reading");

Promise.all([info.deviceModel(), info.osVersion(), info.appInfo()]).then(
  ([model, os, app]) =>
    summary.set([model.identifier ?? "unknown model", os.full ?? "unknown OS", app.version].join(" / ")),
  (error: unknown) => summary.set(asDeviceInfoError(error).code),
);

export function AboutRow() {
  return (
    <View class="flex-1 p-4">
      <Text>{summary()}</Text>
    </View>
  );
}
```

```rust
use nsh_device_info::{DeviceInfo, DeviceInfoError};

pub async fn summary() -> Result<String, DeviceInfoError> {
    let info = DeviceInfo::new();
    let model = info.device_model().await?;
    let os = info.os_version().await?;
    let version = match info.app_info().await {
        Ok(app) => app.version,
        Err(_) => env!("CARGO_PKG_VERSION").to_owned(),
    };
    Ok(format!(
        "{} / {} / {}",
        model.identifier.unwrap_or_else(|| "unknown model".to_owned()),
        os.full.unwrap_or_else(|| "unknown OS".to_owned()),
        version,
    ))
}
```

## Platform support

| Platform | Model | OS version | App info |
| --- | --- | --- | --- |
| iOS | `utsname.machine` | `UIDevice.systemVersion` | `NSBundle` |
| macOS | sysctl `hw.model` | `os_info` | `NSBundle` |
| Android | `Build.MODEL` | API level and release string | Package manager |
| Windows | `SystemProductName` from the registry | `os_info` | The exe's version resource |
| Linux | DMI product name or device tree model | `os_info` | TSX only, from build metadata |
| Web | UA-CH `model` where the browser has it | UA-CH, else the user agent | TSX only, from build metadata |

## Limits

- `name` on the model is `null` on every built-in backend. Use `identifier`.
- On Android, `major` is the API level, not the Android version. The version string is in `full`.
- The Rust crate fails `app_info` with `ERR_DEVICE_INFO_NOT_AVAILABLE` on Linux and the web.
- Signing digest and installer store are filled in on Android only.
- The Apple, Android and web code compiles in CI but has not run on a device, simulator or browser there.

See the [parity notes](https://github.com/SuperNSH/device-info/blob/master/docs/parity.md) for each reference field.
