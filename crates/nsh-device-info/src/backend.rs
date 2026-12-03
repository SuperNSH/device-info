use std::{future::Future, pin::Pin};

use crate::{
    error::DeviceInfoError,
    info::{AppInfo, Model, OsVersion},
};

pub type BackendFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

pub trait Backend: Send + Sync {
    fn device_model(&self) -> BackendFuture<'_, Result<Model, DeviceInfoError>>;

    fn os_version(&self) -> BackendFuture<'_, Result<OsVersion, DeviceInfoError>>;

    fn app_info(&self) -> BackendFuture<'_, Result<AppInfo, DeviceInfoError>>;
}
