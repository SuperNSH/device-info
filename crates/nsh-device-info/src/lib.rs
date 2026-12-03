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
    match () {
        _ if cfg!(target_os = "ios") => nsh_core::platform::Os::Ios,
        _ if cfg!(target_os = "android") => nsh_core::platform::Os::Android,
        _ if cfg!(target_os = "macos") => nsh_core::platform::Os::MacOs,
        _ if cfg!(target_os = "windows") => nsh_core::platform::Os::Windows,
        _ if cfg!(target_os = "linux") => nsh_core::platform::Os::Linux,
        _ if cfg!(target_family = "wasm") => nsh_core::platform::Os::Web,
        _ => nsh_core::platform::Os::Ios,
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
    }
}
