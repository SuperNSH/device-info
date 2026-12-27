use nsh_device_info::{DeviceInfo, ErrorKind};

const HAS_A_SOURCE: bool = cfg!(not(target_os = "android"));

#[tokio::test]
async fn the_model_is_read_from_the_operating_system() {
    let answer = DeviceInfo::new().device_model().await;
    if HAS_A_SOURCE {
        let identifier = answer.ok().and_then(|model| model.identifier);
        assert!(
            identifier.is_some_and(|value| !value.is_empty()),
            "a real machine names its model"
        );
    } else {
        assert_eq!(answer.map_err(|e| e.kind()), Err(ErrorKind::NotAvailable));
    }
}

#[tokio::test]
async fn the_os_version_is_read_from_a_thread_that_is_not_the_main_one() {
    let answer = DeviceInfo::new().os_version().await;
    if HAS_A_SOURCE {
        let version = answer.unwrap_or_else(|error| panic!("os_version failed: {}", error.code()));
        assert!(version.major > 0, "got {version:?}");
        assert!(version.full.is_some_and(|full| !full.is_empty()));
    } else {
        assert_eq!(answer.map_err(|e| e.kind()), Err(ErrorKind::NotAvailable));
    }
}

#[tokio::test]
async fn a_program_with_no_bundle_and_no_engine_has_no_app_info() {
    let answer = DeviceInfo::new().app_info().await;
    assert_eq!(answer.map_err(|e| e.kind()), Err(ErrorKind::NotAvailable));
}
