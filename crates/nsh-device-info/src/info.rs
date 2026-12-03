#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Model {
    pub identifier: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OsVersion {
    pub major: u16,
    pub minor: u16,
    pub full: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppInfo {
    pub app_name: String,
    pub package_name: String,
    pub version: String,
    pub build_number: String,
    pub build_signature: Option<String>,
    pub installer_store: Option<String>,
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) fn from_os_info(info: &os_info::Info) -> OsVersion {
    from_os_version(info.version())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
fn from_os_version(version: &os_info::Version) -> OsVersion {
    match version {
        os_info::Version::Semantic(major, minor, patch) => OsVersion {
            major: *major as u16,
            minor: *minor as u16,
            full: Some(format!("{major}.{minor}.{patch}")),
        },
        os_info::Version::Custom(custom) => OsVersion {
            major: 0,
            minor: 0,
            full: Some(custom.clone()),
        },
        os_info::Version::Rolling(rolling) => OsVersion {
            major: 0,
            minor: 0,
            full: rolling.clone(),
        },
        os_info::Version::Unknown => OsVersion {
            major: 0,
            minor: 0,
            full: None,
        },
    }
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
impl OsVersion {
    pub(crate) fn from_os_info(info: &os_info::Info) -> OsVersion {
        from_os_info(info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_data_starts_empty() {
        assert_eq!(Model::default().identifier, None);
        assert_eq!(Model::default().name, None);
        assert_eq!(OsVersion::default().major, 0);
        assert_eq!(OsVersion::default().minor, 0);
        assert_eq!(OsVersion::default().full, None);
        assert_eq!(AppInfo::default().app_name, "");
        assert_eq!(AppInfo::default().package_name, "");
        assert_eq!(AppInfo::default().version, "");
        assert_eq!(AppInfo::default().build_number, "");
        assert_eq!(AppInfo::default().build_signature, None);
        assert_eq!(AppInfo::default().installer_store, None);
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn from_os_info_maps_every_version_variant() {
        let semantic = from_os_version(&os_info::Version::Semantic(15, 2, 7));
        assert_eq!(
            (semantic.major, semantic.minor, semantic.full.as_deref()),
            (15, 2, Some("15.2.7"))
        );

        let unnumbered = from_os_version(&os_info::Version::Semantic(26, 0, 1));
        assert_eq!(
            (
                unnumbered.major,
                unnumbered.minor,
                unnumbered.full.as_deref()
            ),
            (26, 0, Some("26.0.1"))
        );

        let custom = from_os_version(&os_info::Version::Custom("nixos 25.05".to_owned()));
        assert_eq!(
            (custom.major, custom.minor, custom.full.as_deref()),
            (0, 0, Some("nixos 25.05"))
        );

        let dated = from_os_version(&os_info::Version::Rolling(Some("2025.11".to_owned())));
        assert_eq!(
            (dated.major, dated.minor, dated.full.as_deref()),
            (0, 0, Some("2025.11"))
        );

        let undated = from_os_version(&os_info::Version::Rolling(None));
        assert_eq!(
            (undated.major, undated.minor, undated.full.as_deref()),
            (0, 0, None)
        );

        let unknown = from_os_version(&os_info::Version::Unknown);
        assert_eq!(
            (unknown.major, unknown.minor, unknown.full.as_deref()),
            (0, 0, None)
        );
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn from_os_info_reads_an_infos_version() {
        let unknown = from_os_info(&os_info::Info::unknown());
        assert_eq!(unknown.major, 0);
        assert_eq!(unknown.minor, 0);
        assert_eq!(unknown.full, None);
    }

    #[cfg(any(target_os = "windows", target_os = "linux"))]
    #[test]
    fn both_from_os_info_spellings_answer_the_same() {
        let free = from_os_info(&os_info::Info::unknown());
        let method = OsVersion::from_os_info(&os_info::Info::unknown());
        assert_eq!(method, free);
    }
}
