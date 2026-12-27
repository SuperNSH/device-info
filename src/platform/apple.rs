#[cfg(target_os = "macos")]
use std::{ffi::c_void, ptr};
use std::{future, path::Path};

#[cfg(target_os = "macos")]
use objc2::{rc::Retained, runtime::AnyObject};
#[cfg(target_os = "macos")]
use objc2_foundation::NSData;
use objc2_foundation::{NSBundle, NSProcessInfo, NSString};

use crate::{
    backend::{Backend, BackendFuture},
    error::{DeviceInfoError, ErrorKind},
    info::{AppInfo, Model, OsVersion},
};

pub(crate) struct NativeBackend;

impl Backend for NativeBackend {
    fn device_model(&self) -> BackendFuture<'_, Result<Model, DeviceInfoError>> {
        Box::pin(future::ready(read_model()))
    }

    fn os_version(&self) -> BackendFuture<'_, Result<OsVersion, DeviceInfoError>> {
        Box::pin(future::ready(Ok(read_os_version())))
    }

    fn app_info(&self) -> BackendFuture<'_, Result<AppInfo, DeviceInfoError>> {
        Box::pin(future::ready(read_app_info()))
    }
}

#[cfg(target_os = "macos")]
fn read_model() -> Result<Model, DeviceInfoError> {
    mac_model()
}

#[cfg(target_os = "ios")]
fn read_model() -> Result<Model, DeviceInfoError> {
    ios_model()
}

#[cfg(not(any(target_os = "ios", target_os = "macos")))]
fn read_model() -> Result<Model, DeviceInfoError> {
    Err(DeviceInfoError::new(ErrorKind::NotAvailable))
}

fn read_os_version() -> OsVersion {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    os_version_from_parts(
        version.majorVersion,
        version.minorVersion,
        version.patchVersion,
        cfg!(target_os = "macos"),
    )
}

fn os_version_from_parts(major: isize, minor: isize, patch: isize, keep_patch: bool) -> OsVersion {
    let full = if patch == 0 && !keep_patch {
        format!("{major}.{minor}")
    } else {
        format!("{major}.{minor}.{patch}")
    };
    let number = |part: isize| u16::try_from(part.max(0)).unwrap_or(u16::MAX);
    OsVersion {
        major: number(major),
        minor: number(minor),
        full: Some(full),
    }
}

#[cfg(target_os = "ios")]
fn ios_model() -> Result<Model, DeviceInfoError> {
    // SAFETY: an all-zero utsname is a valid buffer; nothing reads it before uname does.
    let mut un: libc::utsname = unsafe { std::mem::zeroed() };
    // SAFETY: `un` is a live, writable utsname that uname fills in place.
    let named = unsafe { libc::uname(&mut un) } == 0;
    if !named {
        return Err(DeviceInfoError::new(ErrorKind::Backend).with_status(errno_status()));
    }
    let machine = c_string(&un.machine);
    Ok(Model {
        identifier: (!machine.is_empty()).then_some(machine),
        name: None,
    })
}

#[cfg(any(target_os = "macos", test))]
const HW_MODEL_SYSCTL: &str = "hw.model";

#[cfg(any(target_os = "macos", test))]
fn sysctl_mib(name: &str) -> Option<[libc::c_int; 2]> {
    match name {
        HW_MODEL_SYSCTL => Some([libc::CTL_HW, libc::HW_MODEL]),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
fn mac_model() -> Result<Model, DeviceInfoError> {
    let Some(mut mib) = sysctl_mib(HW_MODEL_SYSCTL) else {
        return Err(DeviceInfoError::new(ErrorKind::Backend));
    };
    let mut model: [libc::c_char; 64] = [0; 64];
    let mut len = model.len();
    // SAFETY: `mib` and `model` stay live and `len` is `model`'s size, so sysctl writes in bounds.
    let status = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            mib.len() as libc::c_uint,
            model.as_mut_ptr().cast(),
            &mut len,
            ptr::null_mut(),
            0,
        )
    };
    if status != 0 {
        return Err(DeviceInfoError::new(ErrorKind::Backend).with_status(errno_status()));
    }
    let model = c_string(&model);
    Ok(Model {
        identifier: (!model.is_empty()).then_some(model),
        name: product_name(),
    })
}

#[cfg(target_os = "macos")]
#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IORegistryEntryFromPath(main_port: u32, path: *const libc::c_char) -> u32;
    fn IORegistryEntryCreateCFProperty(
        entry: u32,
        key: *const NSString,
        allocator: *const c_void,
        options: u32,
    ) -> *mut AnyObject;
    fn IOObjectRelease(object: u32) -> libc::c_int;
}

#[cfg(target_os = "macos")]
fn product_name() -> Option<String> {
    // SAFETY: the path is a C string, and 0 names the default main port.
    let entry = unsafe { IORegistryEntryFromPath(0, c"IODeviceTree:/product".as_ptr()) };
    if entry == 0 {
        return None;
    }
    let key = NSString::from_str("product-name");
    // SAFETY: `entry` is live, CFString and NSString are one object, and the result is owned.
    let property = unsafe {
        Retained::from_raw(IORegistryEntryCreateCFProperty(
            entry,
            Retained::as_ptr(&key),
            ptr::null(),
            0,
        ))
    };
    // SAFETY: `entry` came from IORegistryEntryFromPath and is released once.
    unsafe { IOObjectRelease(entry) };
    let data = property?.downcast::<NSData>().ok()?;
    text_before_nul(&data.to_vec())
}

#[cfg(any(target_os = "macos", test))]
fn text_before_nul(bytes: &[u8]) -> Option<String> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let text = String::from_utf8_lossy(&bytes[..end]).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

#[cfg(target_os = "macos")]
mod signing {
    use std::{ffi::c_void, ptr};

    use objc2::{rc::Retained, runtime::AnyObject};
    use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};

    use crate::platform::hex_uppercase;

    const SIGNING_INFORMATION: u32 = 1 << 1;

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        static kSecCodeInfoCertificates: *const NSString;
        fn SecCodeCopySelf(flags: u32, code: *mut *mut AnyObject) -> i32;
        fn SecCodeCopySigningInformation(
            code: *const AnyObject,
            flags: u32,
            information: *mut *mut AnyObject,
        ) -> i32;
        fn SecCertificateCopyData(certificate: *const AnyObject) -> *mut NSData;
    }

    unsafe extern "C" {
        fn CC_SHA256(data: *const c_void, len: u32, digest: *mut u8) -> *mut u8;
    }

    pub(super) fn of_this_process() -> Option<String> {
        let mut code = ptr::null_mut();
        // SAFETY: `code` is a writable slot that receives an owned SecCode.
        if unsafe { SecCodeCopySelf(0, &mut code) } != 0 {
            return None;
        }
        // SAFETY: a CF object returned by a Copy call is owned and releases as an object.
        let code = unsafe { Retained::from_raw(code) }?;
        of_code(&code)
    }

    pub(super) fn of_code(code: &AnyObject) -> Option<String> {
        let mut information = ptr::null_mut();
        // SAFETY: `code` is a live code object and `information` receives an owned dictionary.
        let status =
            unsafe { SecCodeCopySigningInformation(code, SIGNING_INFORMATION, &mut information) };
        if status != 0 {
            return None;
        }
        // SAFETY: the dictionary is owned, and CFDictionary and NSDictionary are one object.
        let information = unsafe { Retained::from_raw(information) }?
            .downcast::<NSDictionary>()
            .ok()?;
        // SAFETY: a constant string the framework exports for the life of the process.
        let key = unsafe { &*kSecCodeInfoCertificates };
        let certificates = information.objectForKey(key)?.downcast::<NSArray>().ok()?;
        let leaf = certificates.firstObject()?;
        // SAFETY: the array holds SecCertificates, and the data returned is owned.
        let data = unsafe { Retained::from_raw(SecCertificateCopyData(Retained::as_ptr(&leaf))) }?;
        Some(hex_uppercase(&sha256(&data.to_vec())?))
    }

    fn sha256(bytes: &[u8]) -> Option<[u8; 32]> {
        let len = u32::try_from(bytes.len()).ok()?;
        let mut digest = [0; 32];
        // SAFETY: `bytes` is `len` bytes long and `digest` holds the 32 bytes SHA-256 writes.
        unsafe { CC_SHA256(bytes.as_ptr().cast(), len, digest.as_mut_ptr()) };
        Some(digest)
    }
}

#[cfg(target_os = "macos")]
fn build_signature() -> Option<String> {
    signing::of_this_process()
}

#[cfg(not(target_os = "macos"))]
fn build_signature() -> Option<String> {
    None
}

const SIMULATOR_STORE: &str = "com.apple.simulator";
const TESTFLIGHT_STORE: &str = "com.apple.testflight";
const APP_STORE: &str = "com.apple";

fn store_from_receipt(
    path: &str,
    exists: bool,
    provisioned: bool,
    ios: bool,
) -> Option<&'static str> {
    if ios && path.contains("CoreSimulator") {
        return Some(SIMULATOR_STORE);
    }
    if provisioned {
        return None;
    }
    let testflight = path.ends_with("/sandboxReceipt") && (ios || exists);
    if testflight {
        Some(TESTFLIGHT_STORE)
    } else if exists {
        Some(APP_STORE)
    } else {
        None
    }
}

fn installer_store(bundle: &NSBundle) -> Option<String> {
    let path = bundle.appStoreReceiptURL()?.path()?.to_string();
    let exists = Path::new(&path).exists();
    let provisioned = Path::new(&bundle.bundlePath().to_string())
        .join("embedded.mobileprovision")
        .exists();
    store_from_receipt(&path, exists, provisioned, cfg!(target_os = "ios")).map(str::to_owned)
}

const IDENTIFIER_KEY: &str = "CFBundleIdentifier";
const VERSION_KEY: &str = "CFBundleShortVersionString";
const BUILD_KEY: &str = "CFBundleVersion";
const DISPLAY_NAME_KEY: &str = "CFBundleDisplayName";
const NAME_KEY: &str = "CFBundleName";

fn bundle_string(bundle: &NSBundle, key: &str) -> Option<String> {
    bundle
        .objectForInfoDictionaryKey(&NSString::from_str(key))
        .and_then(|value| value.downcast_ref::<NSString>().map(|s| s.to_string()))
}

fn read_app_info() -> Result<AppInfo, DeviceInfoError> {
    let bundle = NSBundle::mainBundle();
    let Some(package_name) = bundle_string(&bundle, IDENTIFIER_KEY) else {
        return Err(DeviceInfoError::new(ErrorKind::NotAvailable));
    };
    Ok(AppInfo {
        app_name: bundle_string(&bundle, DISPLAY_NAME_KEY)
            .or_else(|| bundle_string(&bundle, NAME_KEY))
            .unwrap_or_default(),
        package_name,
        version: bundle_string(&bundle, VERSION_KEY).unwrap_or_default(),
        build_number: bundle_string(&bundle, BUILD_KEY).unwrap_or_default(),
        build_signature: build_signature(),
        installer_store: installer_store(&bundle),
    })
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
fn errno_status() -> i64 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as i64
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
fn c_string(bytes: &[libc::c_char]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let text: Vec<u8> = bytes[..end].iter().map(|&b| b as u8).collect();
    String::from_utf8_lossy(&text).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_simulator_machine(machine: &str) -> bool {
        matches!(machine, "i386" | "x86_64" | "arm64" | "arm64e")
    }

    #[test]
    fn a_simulator_reports_a_simulator_model() {
        assert!(is_simulator_machine("x86_64"));
        assert!(is_simulator_machine("arm64"));
        assert!(!is_simulator_machine("iPhone16,2"));
        assert!(!is_simulator_machine("Mac15,6"));
    }

    #[test]
    fn the_release_keys_name_the_right_fields() {
        assert_eq!(VERSION_KEY, "CFBundleShortVersionString");
        assert_eq!(BUILD_KEY, "CFBundleVersion");
        assert_eq!(DISPLAY_NAME_KEY, "CFBundleDisplayName");
        assert_eq!(NAME_KEY, "CFBundleName");
        assert_eq!(IDENTIFIER_KEY, "CFBundleIdentifier");
    }

    #[test]
    fn the_sysctl_name_resolves_to_the_hw_model_mib() {
        assert_eq!(
            sysctl_mib(HW_MODEL_SYSCTL),
            Some([libc::CTL_HW, libc::HW_MODEL])
        );
        assert_eq!(sysctl_mib("hw.machine"), None);
        assert_eq!(sysctl_mib("kern.ostype"), None);
    }

    #[test]
    fn operating_system_version_assembles_major_minor_patch() {
        let ios = |major, minor, patch| os_version_from_parts(major, minor, patch, false);
        let version = ios(18, 1, 0);
        assert_eq!((version.major, version.minor), (18, 1));
        assert_eq!(version.full.as_deref(), Some("18.1"));
        assert_eq!(ios(18, 1, 2).full.as_deref(), Some("18.1.2"));
        assert_eq!(
            os_version_from_parts(15, 0, 0, true).full.as_deref(),
            Some("15.0.0")
        );
        assert_eq!(ios(-1, 70_000, 0).major, 0);
        assert_eq!(ios(-1, 70_000, 0).minor, u16::MAX);
    }

    #[test]
    fn a_registry_string_ends_at_its_nul() {
        assert_eq!(
            text_before_nul(b"MacBook Air (M2, 2022)\0").as_deref(),
            Some("MacBook Air (M2, 2022)")
        );
        assert_eq!(text_before_nul(b"\0"), None);
        assert_eq!(text_before_nul(b""), None);
    }

    #[test]
    fn the_receipt_names_the_store() {
        let phone = "/private/var/containers/Bundle/Application/A/x.app/StoreKit";
        let receipt = format!("{phone}/receipt");
        let sandbox = format!("{phone}/sandboxReceipt");
        let simulator = "/Users/u/Library/Developer/CoreSimulator/x/StoreKit/sandboxReceipt";
        assert_eq!(
            store_from_receipt(simulator, false, false, true),
            Some("com.apple.simulator")
        );
        assert_eq!(
            store_from_receipt(&sandbox, true, false, true),
            Some("com.apple.testflight")
        );
        assert_eq!(
            store_from_receipt(&receipt, true, false, true),
            Some("com.apple")
        );
        assert_eq!(store_from_receipt(&sandbox, false, true, true), None);
        assert_eq!(store_from_receipt(&receipt, false, false, true), None);
        let mac = "/Applications/X.app/Contents/_MASReceipt/receipt";
        assert_eq!(
            store_from_receipt(mac, true, false, false),
            Some("com.apple")
        );
        assert_eq!(store_from_receipt(mac, false, false, false), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_signing_digest_is_the_leaf_certificate_codesign_reports() {
        use objc2_foundation::NSURL;
        use std::process::Command;

        #[link(name = "Security", kind = "framework")]
        unsafe extern "C" {
            fn SecStaticCodeCreateWithPath(
                path: *const NSURL,
                flags: u32,
                code: *mut *mut AnyObject,
            ) -> i32;
        }

        let url = NSURL::fileURLWithPath(&NSString::from_str("/bin/ls"));
        let mut code = ptr::null_mut();
        // SAFETY: `url` is live and `code` receives an owned static code object.
        let status = unsafe { SecStaticCodeCreateWithPath(Retained::as_ptr(&url), 0, &mut code) };
        assert_eq!(status, 0);
        // SAFETY: an owned CF object from a Create call.
        let code = unsafe { Retained::from_raw(code) }.expect("a static code object");

        let directory = std::env::temp_dir().join(format!("device-info-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a scratch directory");
        let extracted = Command::new("codesign")
            .current_dir(&directory)
            .args(["-d", "--extract-certificates", "/bin/ls"])
            .status()
            .expect("codesign runs");
        assert!(extracted.success());
        let digest = Command::new("shasum")
            .current_dir(&directory)
            .args(["-a", "256", "codesign0"])
            .output()
            .expect("shasum runs");
        let expected = String::from_utf8_lossy(&digest.stdout)
            .split_whitespace()
            .next()
            .expect("a digest")
            .to_uppercase();
        std::fs::remove_dir_all(&directory).expect("the scratch directory goes");

        assert_eq!(signing::of_code(&code), Some(expected));
        assert_eq!(signing::of_this_process(), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_mac_reports_the_product_name_its_registry_holds() {
        let registry = std::process::Command::new("ioreg")
            .args(["-p", "IODeviceTree", "-n", "product", "-r", "-d", "1"])
            .output()
            .expect("ioreg runs");
        let registry = String::from_utf8_lossy(&registry.stdout).into_owned();
        let listed = registry
            .lines()
            .find(|line| line.contains("\"product-name\""))
            .and_then(|line| line.split('"').nth(3))
            .map(str::to_owned);
        assert_eq!(product_name(), listed);
    }
}
