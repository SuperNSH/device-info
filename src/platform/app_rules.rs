use nsh_core::platform::{AppInfo as Build, Os};

use crate::{
    error::{DeviceInfoError, ErrorKind},
    info::AppInfo,
};

pub(crate) fn resolve(
    native: Result<AppInfo, DeviceInfoError>,
    build: Option<Build>,
    os: Os,
) -> Result<AppInfo, DeviceInfoError> {
    let build = build.filter(|build| {
        build.id.is_some()
            || build.name.is_some()
            || build.version.is_some()
            || build.build.is_some()
    });
    let mut app = match native {
        Ok(app) => app,
        Err(error) if error.kind() == ErrorKind::NotAvailable && build.is_some() => {
            AppInfo::default()
        }
        Err(error) => return Err(error),
    };
    if let Some(build) = build {
        let development = build.development;
        let number = build.build.map(|number| number.to_string());
        fill(&mut app.app_name, build.name, development);
        fill(&mut app.package_name, build.id, os == Os::Windows);
        fill(&mut app.version, build.version, development);
        fill(&mut app.build_number, number, development);
    }
    Ok(app)
}

fn fill(field: &mut String, built: Option<String>, built_wins: bool) {
    if let Some(value) = built
        && (built_wins || field.is_empty())
    {
        *field = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(development: bool) -> Build {
        let mut build = Build::default();
        build.id = Some("dev.supernsh.notes".to_owned());
        build.name = Some("Notes".to_owned());
        build.version = Some("2.3.4".to_owned());
        build.build = Some(234);
        build.development = development;
        build
    }

    fn platform() -> AppInfo {
        AppInfo {
            app_name: "Host".to_owned(),
            package_name: "host".to_owned(),
            version: "0.1.0".to_owned(),
            build_number: "1".to_owned(),
            build_signature: Some("AB".to_owned()),
            installer_store: Some("store".to_owned()),
        }
    }

    fn from_the_build() -> AppInfo {
        AppInfo {
            app_name: "Notes".to_owned(),
            package_name: "dev.supernsh.notes".to_owned(),
            version: "2.3.4".to_owned(),
            build_number: "234".to_owned(),
            build_signature: None,
            installer_store: None,
        }
    }

    fn not_available() -> Result<AppInfo, DeviceInfoError> {
        Err(DeviceInfoError::new(ErrorKind::NotAvailable))
    }

    #[test]
    fn a_platform_with_no_source_answers_from_the_build() {
        for os in [
            Os::Linux,
            Os::Web,
            Os::MacOs,
            Os::Windows,
            Os::Ios,
            Os::Android,
        ] {
            assert_eq!(
                resolve(not_available(), Some(build(false)), os),
                Ok(from_the_build())
            );
        }
    }

    #[test]
    fn no_source_and_no_build_stays_not_available() {
        assert_eq!(resolve(not_available(), None, Os::Linux), not_available());
        assert_eq!(
            resolve(not_available(), Some(Build::default()), Os::Linux),
            not_available()
        );
    }

    #[test]
    fn a_backend_failure_is_not_hidden_by_the_build() {
        let failed = Err(DeviceInfoError::new(ErrorKind::Backend).with_status(5));
        assert_eq!(
            resolve(failed.clone(), Some(build(true)), Os::Linux),
            failed
        );
    }

    #[test]
    fn a_release_build_keeps_the_platform_answer() {
        assert_eq!(
            resolve(Ok(platform()), Some(build(false)), Os::MacOs),
            Ok(platform())
        );
    }

    #[test]
    fn a_development_build_reports_the_app_not_its_host() {
        let answer = resolve(Ok(platform()), Some(build(true)), Os::MacOs);
        assert_eq!(
            answer,
            Ok(AppInfo {
                package_name: "host".to_owned(),
                build_signature: Some("AB".to_owned()),
                installer_store: Some("store".to_owned()),
                ..from_the_build()
            })
        );
    }

    #[test]
    fn windows_takes_the_package_name_from_the_app_id() {
        let answer = resolve(Ok(platform()), Some(build(false)), Os::Windows);
        assert_eq!(
            answer,
            Ok(AppInfo {
                package_name: "dev.supernsh.notes".to_owned(),
                ..platform()
            })
        );
    }

    #[test]
    fn fields_the_platform_left_empty_come_from_the_build() {
        let store_only = AppInfo {
            installer_store: Some("flatpak".to_owned()),
            ..AppInfo::default()
        };
        assert_eq!(
            resolve(Ok(store_only), Some(build(false)), Os::Linux),
            Ok(AppInfo {
                installer_store: Some("flatpak".to_owned()),
                ..from_the_build()
            })
        );
    }
}
