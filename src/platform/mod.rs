#[cfg(target_os = "android")]
mod android;
mod app_rules;
#[cfg(target_vendor = "apple")]
mod apple;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(any(
    target_vendor = "apple",
    target_os = "android",
    target_os = "linux",
    target_os = "windows",
    target_family = "wasm"
)))]
mod unsupported;
#[cfg(any(target_family = "wasm", test))]
mod web;
#[cfg(target_os = "windows")]
mod windows;

use std::sync::Arc;

use crate::{
    backend::{Backend, BackendFuture},
    error::DeviceInfoError,
    info::{AppInfo, Model, OsVersion},
};

#[cfg(target_os = "android")]
use android::NativeBackend;
#[cfg(target_vendor = "apple")]
use apple::NativeBackend;
#[cfg(target_os = "linux")]
use linux::NativeBackend;
#[cfg(not(any(
    target_vendor = "apple",
    target_os = "android",
    target_os = "linux",
    target_os = "windows",
    target_family = "wasm"
)))]
use unsupported::NativeBackend;
#[cfg(target_family = "wasm")]
use web::NativeBackend;
#[cfg(target_os = "windows")]
use windows::NativeBackend;

pub(crate) fn default_backend() -> Arc<dyn Backend> {
    Arc::new(NshBackend(NativeBackend))
}

struct NshBackend(NativeBackend);

impl Backend for NshBackend {
    fn device_model(&self) -> BackendFuture<'_, Result<Model, DeviceInfoError>> {
        self.0.device_model()
    }

    fn os_version(&self) -> BackendFuture<'_, Result<OsVersion, DeviceInfoError>> {
        self.0.os_version()
    }

    fn app_info(&self) -> BackendFuture<'_, Result<AppInfo, DeviceInfoError>> {
        Box::pin(async {
            let build = engine_app_info();
            let native = self.0.app_info().await;
            app_rules::resolve(native, build, crate::current_os())
        })
    }
}

fn engine_app_info() -> Option<nsh_core::platform::AppInfo> {
    nsh_core::element::engine_id()?;
    nsh_core::element::app_info()
}

#[cfg(any(target_vendor = "apple", target_os = "android", target_os = "windows"))]
fn hex_uppercase(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}
