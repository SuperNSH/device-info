mod backend;
mod error;
mod info;
mod mock;
mod native;
mod platform;

use std::sync::Arc;

use nsh_core::prelude::*;

pub use backend::{Backend, BackendFuture};
pub use error::{DeviceInfoError, ErrorKind};
pub use info::{AppInfo, Model, OsVersion};
pub use mock::MockBackend;
pub use native::{NativeAppInfo, NativeDeviceInfo, NativeModel, NativeOsVersion};

#[derive(Clone)]
pub struct DeviceInfo {
    backend: Arc<dyn Backend>,
}

impl DeviceInfo {
    pub fn new() -> Self {
        Self {
            backend: platform::default_backend(),
        }
    }

    pub fn with_backend(backend: Arc<dyn Backend>) -> Self {
        Self { backend }
    }

    pub fn os(&self) -> nsh_core::platform::Os {
        current_os()
    }

    pub fn supported_os(&self) -> Option<nsh_core::platform::Os> {
        supported_os(std::env::consts::OS, cfg!(target_family = "wasm"))
    }

    pub async fn device_model(&self) -> Result<Model, DeviceInfoError> {
        self.backend.device_model().await
    }

    pub async fn os_version(&self) -> Result<OsVersion, DeviceInfoError> {
        self.backend.os_version().await
    }

    pub async fn app_info(&self) -> Result<AppInfo, DeviceInfoError> {
        self.backend.app_info().await
    }
}

impl Default for DeviceInfo {
    fn default() -> Self {
        Self::new()
    }
}

fn current_os() -> nsh_core::platform::Os {
    supported_os(std::env::consts::OS, cfg!(target_family = "wasm"))
        .unwrap_or_else(|| closest_os(cfg!(target_vendor = "apple")))
}

fn supported_os(target_os: &str, wasm: bool) -> Option<nsh_core::platform::Os> {
    use nsh_core::platform::Os;
    match target_os {
        "ios" => Some(Os::Ios),
        "android" => Some(Os::Android),
        "macos" => Some(Os::MacOs),
        "windows" => Some(Os::Windows),
        "linux" => Some(Os::Linux),
        _ if wasm => Some(Os::Web),
        _ => None,
    }
}

fn closest_os(apple: bool) -> nsh_core::platform::Os {
    if apple {
        nsh_core::platform::Os::Ios
    } else {
        nsh_core::platform::Os::Linux
    }
}

#[native_module("nsh-device-info/native")]
fn native(registry: &mut Registry) {
    registry.class::<NativeDeviceInfo>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::platform::Os;

    #[test]
    fn os_follows_the_build_target() {
        for (os, name) in [
            (Os::Ios, "ios"),
            (Os::Android, "android"),
            (Os::MacOs, "macos"),
            (Os::Windows, "windows"),
            (Os::Linux, "linux"),
            (Os::Web, "web"),
        ] {
            assert_eq!(os.name(), name);
        }
        let expected = match () {
            _ if cfg!(target_os = "ios") => Os::Ios,
            _ if cfg!(target_os = "android") => Os::Android,
            _ if cfg!(target_os = "macos") => Os::MacOs,
            _ if cfg!(target_os = "windows") => Os::Windows,
            _ if cfg!(target_os = "linux") => Os::Linux,
            _ if cfg!(target_family = "wasm") => Os::Web,
            _ => Os::Ios,
        };
        assert_eq!(DeviceInfo::new().os(), expected);
        assert_eq!(DeviceInfo::new().supported_os(), Some(expected));
    }

    #[test]
    fn a_target_outside_the_six_is_not_called_ios() {
        for target in ["freebsd", "netbsd", "openbsd", "illumos", "redox", "none"] {
            assert_eq!(supported_os(target, false), None);
        }
        assert_eq!(closest_os(false), Os::Linux);
        assert_eq!(closest_os(true), Os::Ios);
        assert_eq!(supported_os("unknown", true), Some(Os::Web));
    }
}
