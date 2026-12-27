---
title: Reading device info
summary: What each field holds on each platform, how errors work, and how to test.
---

## The three answers

| Call | Fields in TSX | Fields in Rust |
| --- | --- | --- |
| `deviceModel` | `identifier`, `name` | `identifier`, `name` |
| `osVersion` | `major`, `minor`, `full` | `major`, `minor`, `full` |
| `appInfo` | `appName`, `packageName`, `version`, `buildNumber`, `buildSignature`, `installerStore` | `app_name`, `package_name`, `version`, `build_number`, `build_signature`, `installer_store` |

Missing data inside an answer is not an error. A missing model value is `null` (`None` in Rust), a missing version number is `0`, and a missing app string is empty. `buildSignature` and `installerStore` are `null` when missing.

On Linux, a custom or rolling version keeps its text in `full` and reports `0` for the numbers.

## App info on Linux and web

The crate has no app bundle to read there. In TSX, `rustBackend` then fills the name, id, version and build from the runtime's own build metadata. It does this only for the "not available" error, so a failed read still reaches you.

## Errors

There are two codes.

| Code | Meaning |
| --- | --- |
| `ERR_DEVICE_INFO_NOT_AVAILABLE` | This target has no source for the answer |
| `ERR_DEVICE_INFO_BACKEND` | The read failed |

Handle each call on its own if one missing answer should not hide the others.

```tsx
import { asDeviceInfoError, DeviceInfo } from "nsh-device-info";

const info = new DeviceInfo();

export async function versionLabel() {
  try {
    const app = await info.appInfo();
    return app.version + " (" + app.buildNumber + ")";
  } catch (error: unknown) {
    return asDeviceInfoError(error).code;
  }
}
```

```rust
use nsh_device_info::DeviceInfo;

pub async fn version_label() -> String {
    match DeviceInfo::new().app_info().await {
        Ok(app) => format!("{} ({})", app.version, app.build_number),
        Err(error) => error.code().to_owned(),
    }
}
```

In Rust, `error.status()` holds the platform's status where it reports one. On iOS, call `os_version` on the main thread. From another thread it fails with `ERR_DEVICE_INFO_BACKEND`.

## Test with seeded values

```tsx
import { DeviceInfo } from "nsh-device-info";
import { memoryBackend } from "nsh-device-info/memory";

export function seededInfo() {
  const backend = memoryBackend({
    model: { identifier: "iPhone16,2", name: null },
    osVersion: { major: 18, minor: 1, full: "18.1" },
    appInfo: "ERR_DEVICE_INFO_NOT_AVAILABLE",
  });
  return new DeviceInfo(backend);
}
```

```rust
use std::sync::Arc;

use nsh_device_info::{DeviceInfo, DeviceInfoError, ErrorKind, MockBackend, Model};

pub fn seeded_info() -> DeviceInfo {
    let mock = MockBackend::new();
    mock.set_device_model(Ok(Model {
        identifier: Some("iPhone16,2".to_owned()),
        name: None,
    }));
    mock.set_app_info(Err(DeviceInfoError::new(ErrorKind::NotAvailable)));
    DeviceInfo::with_backend(Arc::new(mock))
}
```
