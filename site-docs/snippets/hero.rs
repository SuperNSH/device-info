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
