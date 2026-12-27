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
| iOS | `utsname.machine` | `NSProcessInfo` | `NSBundle` |
| macOS | sysctl `hw.model`, and the product name on Apple silicon | `NSProcessInfo` | `NSBundle` |
| Android | `Build.MODEL` | API level and release string | Package manager |
| Windows | `SystemProductName` from the registry | `os_info` | The exe's version resource, with the app's id |
| Linux | DMI product name or device tree model | `os_info` | NSH's metadata from `nsh.json` |
| Web | UA-CH `model` where the browser has it | UA-CH, else the user agent | NSH's metadata from `nsh.json` |

## Limits

- `name` on the model is `null` except on Apple silicon Macs. iOS has [no public API](https://developer.apple.com/documentation/uikit/uidevice/model) for a marketing name. Use `identifier`.
- On Android, `major` is the API level, not the Android version. The version string is in `full`.
- `buildSignature` is filled on Android, signed macOS apps and signed Windows exes. iOS, Linux and the web have no public way to read it.
- `installerStore` is `null` for a plain Windows exe, a Linux package other than Flatpak or Snap, and the web. There is no record of who installed those.
- A browser's version numbers differ from the native ones.
- Builds and passes tests in CI. Not yet tried on a real device.

See the [parity notes](https://github.com/SuperNSH/device-info/blob/master/docs/parity.md) for each reference field, and the [README](https://github.com/SuperNSH/device-info#platforms) for every value per platform.
