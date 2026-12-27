use std::{fs, path::Path, sync::mpsc, thread, time::Duration};

use crate::{
    backend::{Backend, BackendFuture},
    error::{DeviceInfoError, ErrorKind},
    info::{AppInfo, Model, OsVersion},
};

pub(crate) struct NativeBackend;

const DMI_PRODUCT_NAME: &str = "/sys/devices/virtual/dmi/id/product_name";

const DEVICE_TREE_MODEL: &str = "/proc/device-tree/model";

const FLATPAK_INFO: &str = "/.flatpak-info";

const OS_VERSION_LIMIT: Duration = Duration::from_secs(10);

fn identifier_from(content: &str) -> Option<String> {
    let trimmed = content.trim_end_matches(|c: char| c == '\0' || c.is_whitespace());
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn read_identifier(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .as_deref()
        .and_then(identifier_from)
}

fn read_model() -> Model {
    Model {
        identifier: read_identifier(DMI_PRODUCT_NAME)
            .or_else(|| read_identifier(DEVICE_TREE_MODEL)),
        name: None,
    }
}

fn current_os_version() -> OsVersion {
    OsVersion::from_os_info(&os_info::get())
}

fn within<T: Send + 'static>(
    limit: Duration,
    read: impl FnOnce() -> T + Send + 'static,
) -> Result<T, DeviceInfoError> {
    let (answer, answered) = mpsc::sync_channel(1);
    thread::Builder::new()
        .spawn(move || answer.send(read()))
        .map_err(|_| DeviceInfoError::new(ErrorKind::Backend))?;
    answered
        .recv_timeout(limit)
        .map_err(|_| DeviceInfoError::new(ErrorKind::Backend))
}

async fn off_this_thread<T: Send + 'static>(
    read: impl FnOnce() -> T + Send + 'static,
) -> Result<T, DeviceInfoError> {
    match tokio::runtime::Handle::try_current() {
        Ok(runtime) => runtime
            .spawn_blocking(move || within(OS_VERSION_LIMIT, read))
            .await
            .map_err(|_| DeviceInfoError::new(ErrorKind::Backend))?,
        Err(_) => within(OS_VERSION_LIMIT, read),
    }
}

fn packaging_store(flatpak: bool, snap: Option<&Path>, exe: Option<&Path>) -> Option<&'static str> {
    if flatpak {
        return Some("flatpak");
    }
    let inside = snap
        .zip(exe)
        .is_some_and(|(root, exe)| !root.as_os_str().is_empty() && exe.starts_with(root));
    inside.then_some("snap")
}

fn installer_store() -> Option<&'static str> {
    let snap = std::env::var_os("SNAP");
    let exe = std::env::current_exe().ok();
    packaging_store(
        Path::new(FLATPAK_INFO).exists(),
        snap.as_deref().map(Path::new),
        exe.as_deref(),
    )
}

fn packaged_app_info(store: Option<&str>) -> Result<AppInfo, DeviceInfoError> {
    store
        .map(|store| AppInfo {
            installer_store: Some(store.to_owned()),
            ..AppInfo::default()
        })
        .ok_or_else(|| DeviceInfoError::new(ErrorKind::NotAvailable))
}

impl Backend for NativeBackend {
    fn device_model(&self) -> BackendFuture<'_, Result<Model, DeviceInfoError>> {
        Box::pin(async { Ok(read_model()) })
    }

    fn os_version(&self) -> BackendFuture<'_, Result<OsVersion, DeviceInfoError>> {
        Box::pin(off_this_thread(current_os_version))
    }

    fn app_info(&self) -> BackendFuture<'_, Result<AppInfo, DeviceInfoError>> {
        Box::pin(async { packaged_app_info(installer_store()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sources_are_the_dmi_product_name_and_the_device_tree_model() {
        assert_eq!(DMI_PRODUCT_NAME, "/sys/devices/virtual/dmi/id/product_name");
        assert_eq!(DEVICE_TREE_MODEL, "/proc/device-tree/model");
    }

    #[test]
    fn trailing_nuls_and_whitespace_are_stripped_from_the_identifier() {
        assert_eq!(
            identifier_from("Mac15,6\n\u{0}").as_deref(),
            Some("Mac15,6")
        );
        assert_eq!(
            identifier_from("  Mac15,6\n\u{0}").as_deref(),
            Some("  Mac15,6")
        );
        assert_eq!(
            identifier_from("Raspberry Pi 4 Model B Rev 1.4  \n").as_deref(),
            Some("Raspberry Pi 4 Model B Rev 1.4")
        );
        assert_eq!(
            identifier_from("OptiPlex 7090\u{0}\u{0}\n\u{0}").as_deref(),
            Some("OptiPlex 7090")
        );
    }

    #[tokio::test]
    async fn the_version_read_leaves_the_engine_thread() {
        let here = thread::current().id();
        let there = off_this_thread(|| thread::current().id()).await;
        assert!(there.is_ok_and(|there| there != here));
    }

    #[test]
    fn a_read_that_never_answers_is_a_backend_failure() {
        let answer = within(Duration::from_millis(20), || {
            thread::sleep(Duration::from_secs(2));
        });
        assert_eq!(answer.map_err(|e| e.kind()), Err(ErrorKind::Backend));
    }

    #[test]
    fn a_flatpak_or_a_snap_names_its_store() {
        let snap = Path::new("/snap/notes/12");
        let inside = Path::new("/snap/notes/12/bin/notes");
        let outside = Path::new("/usr/bin/notes");
        assert_eq!(packaging_store(true, None, None), Some("flatpak"));
        assert_eq!(
            packaging_store(false, Some(snap), Some(inside)),
            Some("snap")
        );
        assert_eq!(packaging_store(false, Some(snap), Some(outside)), None);
        assert_eq!(
            packaging_store(false, Some(Path::new("")), Some(inside)),
            None
        );
        assert_eq!(packaging_store(false, None, Some(inside)), None);
    }

    #[test]
    fn only_a_packaged_app_has_an_answer_of_its_own() {
        assert_eq!(
            packaged_app_info(Some("flatpak")).map(|app| app.installer_store),
            Ok(Some("flatpak".to_owned()))
        );
        assert_eq!(
            packaged_app_info(None).map_err(|e| e.kind()),
            Err(ErrorKind::NotAvailable)
        );
    }

    #[test]
    fn blank_content_carries_no_identifier() {
        assert_eq!(identifier_from(""), None);
        assert_eq!(identifier_from("\u{0}\u{0}"), None);
        assert_eq!(identifier_from(" \n\t"), None);
    }

    #[test]
    fn an_unknown_os_info_answer_is_all_zeros() {
        let version = OsVersion::from_os_info(&os_info::Info::unknown());
        assert_eq!(version.major, 0);
        assert_eq!(version.minor, 0);
        assert_eq!(version.full, None);
    }
}
