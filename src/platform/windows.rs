use std::{env, ffi::c_void, iter::once, os::windows::ffi::OsStrExt, path::Path, ptr};

use windows::{
    ApplicationModel::{Package, PackageSignatureKind},
    Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR},
    Win32::Security::Cryptography::{
        CERT_FIND_SUBJECT_CERT, CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
        CERT_QUERY_FORMAT_FLAG_BINARY, CERT_QUERY_OBJECT_FILE, CMSG_SIGNER_CERT_INFO_PARAM,
        CertCloseStore, CertFindCertificateInStore, CertFreeCertificateContext,
        CryptHashCertificate2, CryptMsgClose, CryptMsgGetParam, CryptQueryObject, HCERTSTORE,
        PKCS_7_ASN_ENCODING, X509_ASN_ENCODING,
    },
    Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
    Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
    core::{PCWSTR, w},
};

use crate::{
    backend::{Backend, BackendFuture},
    error::{DeviceInfoError, ErrorKind},
    info::{AppInfo, Model, OsVersion},
    platform::hex_uppercase,
};

pub(crate) struct NativeBackend;

const BIOS_KEY: &str = r"HARDWARE\DESCRIPTION\System\BIOS";

const SYSTEM_PRODUCT_NAME: &str = "SystemProductName";

const TRANSLATION_BLOCK: &str = r"\VarFileInfo\Translation";

const FILE_VERSION: &str = "FileVersion";
const PRODUCT_VERSION: &str = "ProductVersion";
const PRODUCT_NAME: &str = "ProductName";

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(once(0)).collect()
}

fn string_from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

fn string_block(language: u16, codepage: u16, name: &str) -> String {
    format!(r"\StringFileInfo\{language:04x}{codepage:04x}\{name}")
}

fn last_version_part(version: &str) -> &str {
    version.split('.').next_back().unwrap_or("")
}

fn file_stem(exe: &Path) -> String {
    exe.file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
}

fn app_name(product_name: &str, exe: &Path) -> String {
    if product_name.is_empty() {
        file_stem(exe)
    } else {
        product_name.to_owned()
    }
}

fn first_translation(table: &[u8]) -> Option<(u16, u16)> {
    if table.len() < 4 {
        return None;
    }
    let language = u16::from_le_bytes([table[0], table[1]]);
    let codepage = u16::from_le_bytes([table[2], table[3]]);
    Some((language, codepage))
}

fn backend_error(code: WIN32_ERROR) -> DeviceInfoError {
    DeviceInfoError::new(ErrorKind::Backend).with_status(i64::from(code.0))
}

fn not_available() -> DeviceInfoError {
    DeviceInfoError::new(ErrorKind::NotAvailable)
}

fn read_model() -> Result<Model, DeviceInfoError> {
    let subkey = wide(BIOS_KEY);
    let value = wide(SYSTEM_PRODUCT_NAME);
    let mut size = 0u32;
    // SAFETY: both wide buffers outlive the call; no data buffer, so the API only sizes the read.
    let probed = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR::from_raw(subkey.as_ptr()),
            PCWSTR::from_raw(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    if probed == ERROR_FILE_NOT_FOUND {
        return Ok(Model {
            identifier: None,
            name: None,
        });
    }
    if probed != ERROR_SUCCESS {
        return Err(backend_error(probed));
    }
    let mut buffer = vec![0u16; size.div_ceil(2) as usize];
    let mut bytes = (buffer.len() * 2) as u32;
    // SAFETY: `buffer` owns `bytes` zeroed bytes, more than the sized read can write.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR::from_raw(subkey.as_ptr()),
            PCWSTR::from_raw(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast::<c_void>()),
            Some(&mut bytes),
        )
    };
    if read == ERROR_FILE_NOT_FOUND {
        return Ok(Model {
            identifier: None,
            name: None,
        });
    }
    if read != ERROR_SUCCESS {
        return Err(backend_error(read));
    }
    let product = string_from_wide(&buffer);
    Ok(Model {
        identifier: (!product.is_empty()).then_some(product),
        name: None,
    })
}

fn current_os_version() -> OsVersion {
    OsVersion::from_os_info(&os_info::get())
}

fn version_string(block: &[u8], language: u16, codepage: u16, name: &str) -> String {
    let subblock = wide(&string_block(language, codepage, name));
    let mut value: *mut c_void = ptr::null_mut();
    let mut chars = 0u32;
    // SAFETY: `subblock` is NUL-terminated and outlives the call.
    let queried = unsafe {
        VerQueryValueW(
            block.as_ptr().cast::<c_void>(),
            PCWSTR::from_raw(subblock.as_ptr()),
            &mut value,
            &mut chars,
        )
    };
    if !queried.as_bool() || value.is_null() || chars == 0 {
        return String::new();
    }
    // SAFETY: a StringFileInfo value points at `chars` WCHARs inside `block`, NUL included.
    let wide_value = unsafe { std::slice::from_raw_parts(value.cast::<u16>(), chars as usize) };
    string_from_wide(wide_value)
}

struct VersionStrings {
    file_version: String,
    product_version: String,
    product_name: String,
}

fn version_strings(exe: &Path) -> Result<VersionStrings, DeviceInfoError> {
    let path: Vec<u16> = exe.as_os_str().encode_wide().chain(once(0)).collect();
    let filename = PCWSTR::from_raw(path.as_ptr());
    // SAFETY: `path` is NUL-terminated and outlives the call.
    let size = unsafe { GetFileVersionInfoSizeW(filename, None) };
    if size == 0 {
        return Err(not_available());
    }
    let mut block = vec![0u8; size as usize];
    // SAFETY: `block` owns exactly the `size` bytes the API reads the resource into.
    unsafe {
        GetFileVersionInfoW(filename, None, size, block.as_mut_ptr().cast::<c_void>())
            .map_err(|_| not_available())?;
    }
    let mut table: *mut c_void = ptr::null_mut();
    let mut table_bytes = 0u32;
    let subblock = wide(TRANSLATION_BLOCK);
    // SAFETY: `subblock` is NUL-terminated; the returned pointer stays inside `block`.
    let queried = unsafe {
        VerQueryValueW(
            block.as_ptr().cast::<c_void>(),
            PCWSTR::from_raw(subblock.as_ptr()),
            &mut table,
            &mut table_bytes,
        )
    };
    let translation = if queried.as_bool() && !table.is_null() {
        // SAFETY: VerQueryValueW points `table` at `table_bytes` bytes inside `block`.
        Some(unsafe { std::slice::from_raw_parts(table.cast::<u8>(), table_bytes as usize) })
    } else {
        None
    };
    let (language, codepage) = translation
        .and_then(first_translation)
        .ok_or_else(not_available)?;
    let read = |name| version_string(&block, language, codepage, name);
    Ok(VersionStrings {
        file_version: read(FILE_VERSION),
        product_version: read(PRODUCT_VERSION),
        product_name: read(PRODUCT_NAME),
    })
}

fn app_version(product_version: &str, file_version: &str) -> String {
    if product_version.is_empty() {
        file_version.to_owned()
    } else {
        product_version.to_owned()
    }
}

fn store_name(kind: PackageSignatureKind) -> Option<&'static str> {
    match kind {
        PackageSignatureKind::Store => Some("Store"),
        PackageSignatureKind::Developer => Some("Developer"),
        PackageSignatureKind::Enterprise => Some("Enterprise"),
        PackageSignatureKind::System => Some("System"),
        _ => None,
    }
}

fn installer_store() -> Option<String> {
    let kind = Package::Current()
        .and_then(|package| package.SignatureKind())
        .ok()?;
    store_name(kind).map(str::to_owned)
}

fn signing_digest(exe: &Path) -> Option<String> {
    let path: Vec<u16> = exe.as_os_str().encode_wide().chain(once(0)).collect();
    let mut store = HCERTSTORE::default();
    let mut message: *mut c_void = ptr::null_mut();
    // SAFETY: `path` is NUL-terminated and outlives the call; the two out slots are writable.
    unsafe {
        CryptQueryObject(
            CERT_QUERY_OBJECT_FILE,
            path.as_ptr().cast(),
            CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
            CERT_QUERY_FORMAT_FLAG_BINARY,
            0,
            None,
            None,
            None,
            Some(&mut store),
            Some(&mut message),
            None,
        )
    }
    .ok()?;
    let digest = signer_digest(store, message);
    // SAFETY: both handles came from CryptQueryObject and are closed once.
    unsafe {
        let _ = CryptMsgClose(Some(message));
        let _ = CertCloseStore(Some(store), 0);
    }
    digest
}

fn signer_digest(store: HCERTSTORE, message: *const c_void) -> Option<String> {
    let mut size = 0u32;
    // SAFETY: `message` is open; no data buffer, so the call only sizes the answer.
    unsafe { CryptMsgGetParam(message, CMSG_SIGNER_CERT_INFO_PARAM, 0, None, &mut size) }.ok()?;
    let mut signer = vec![0u64; size.div_ceil(8) as usize];
    // SAFETY: `signer` holds at least `size` bytes, aligned for CERT_INFO.
    unsafe {
        CryptMsgGetParam(
            message,
            CMSG_SIGNER_CERT_INFO_PARAM,
            0,
            Some(signer.as_mut_ptr().cast()),
            &mut size,
        )
    }
    .ok()?;
    // SAFETY: `signer` holds the CERT_INFO just written, and `store` is open.
    let certificate = unsafe {
        CertFindCertificateInStore(
            store,
            X509_ASN_ENCODING | PKCS_7_ASN_ENCODING,
            0,
            CERT_FIND_SUBJECT_CERT,
            Some(signer.as_ptr().cast()),
            None,
        )
    };
    if certificate.is_null() {
        return None;
    }
    let mut digest = [0u8; 32];
    let mut length = digest.len() as u32;
    // SAFETY: the context is live until freed below and names `cbCertEncoded` bytes.
    let hashed = unsafe {
        let encoded = std::slice::from_raw_parts(
            (*certificate).pbCertEncoded,
            (*certificate).cbCertEncoded as usize,
        );
        CryptHashCertificate2(
            w!("SHA256"),
            0,
            None,
            Some(encoded),
            Some(digest.as_mut_ptr()),
            &mut length,
        )
    };
    // SAFETY: the context came from CertFindCertificateInStore and is freed once.
    let _ = unsafe { CertFreeCertificateContext(Some(certificate)) };
    hashed.ok()?;
    Some(hex_uppercase(&digest))
}

fn read_app_info() -> Result<AppInfo, DeviceInfoError> {
    let exe = env::current_exe().map_err(|_| not_available())?;
    app_info_of(&exe)
}

fn app_info_of(exe: &Path) -> Result<AppInfo, DeviceInfoError> {
    let strings = version_strings(exe)?;
    Ok(AppInfo {
        app_name: app_name(&strings.product_name, exe),
        package_name: file_stem(exe),
        version: app_version(&strings.product_version, &strings.file_version),
        build_number: last_version_part(&strings.file_version).to_owned(),
        build_signature: signing_digest(exe),
        installer_store: installer_store(),
    })
}

impl Backend for NativeBackend {
    fn device_model(&self) -> BackendFuture<'_, Result<Model, DeviceInfoError>> {
        Box::pin(async { read_model() })
    }

    fn os_version(&self) -> BackendFuture<'_, Result<OsVersion, DeviceInfoError>> {
        Box::pin(async { Ok(current_os_version()) })
    }

    fn app_info(&self) -> BackendFuture<'_, Result<AppInfo, DeviceInfoError>> {
        Box::pin(async { read_app_info() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "reads the exe CI packages"]
    fn packaged_exe_reports_the_app_version() {
        let exe = env::var_os("DEVICE_INFO_PACKAGED_EXE")
            .expect("DEVICE_INFO_PACKAGED_EXE names the packaged exe");
        let app = app_info_of(Path::new(&exe)).expect("the packaged exe has a version resource");
        assert_eq!(
            (app.version.as_str(), app.build_number.as_str()),
            ("1.2.3", "45")
        );
    }

    #[test]
    fn the_app_version_is_the_product_version() {
        assert_eq!(app_version("1.2.3", "1.2.3.45"), "1.2.3");
        assert_eq!(app_version("", "1.2.3.45"), "1.2.3.45");
    }

    #[test]
    fn a_package_signature_kind_names_the_store() {
        assert_eq!(store_name(PackageSignatureKind::Store), Some("Store"));
        assert_eq!(
            store_name(PackageSignatureKind::Developer),
            Some("Developer")
        );
        assert_eq!(
            store_name(PackageSignatureKind::Enterprise),
            Some("Enterprise")
        );
        assert_eq!(store_name(PackageSignatureKind::System), Some("System"));
        assert_eq!(store_name(PackageSignatureKind::None), None);
    }

    #[test]
    fn an_unpackaged_program_has_no_installer() {
        assert_eq!(installer_store(), None);
    }

    #[test]
    fn an_unsigned_exe_has_no_signature() {
        let exe = env::current_exe().expect("the test exe");
        assert_eq!(signing_digest(&exe), None);
    }

    #[test]
    fn the_signing_digest_is_the_signer_certificate_windows_reports() {
        let script = "$s = Get-AuthenticodeSignature (Get-Command pwsh).Source; \
                      (Get-Command pwsh).Source; \
                      $s.SignerCertificate.GetCertHashString([Security.Cryptography.HashAlgorithmName]::SHA256)";
        let output = std::process::Command::new("pwsh")
            .args(["-NoProfile", "-Command", script])
            .output()
            .expect("pwsh runs");
        let output = String::from_utf8_lossy(&output.stdout).into_owned();
        let mut lines = output.lines().map(str::trim);
        let exe = lines.next().expect("the path of pwsh");
        let expected = lines.next().expect("its signer's digest").to_owned();
        assert_eq!(expected.len(), 64);
        assert_eq!(signing_digest(Path::new(exe)), Some(expected));
    }

    #[test]
    fn the_release_keys_name_the_right_fields() {
        assert_eq!(BIOS_KEY, r"HARDWARE\DESCRIPTION\System\BIOS");
        assert_eq!(SYSTEM_PRODUCT_NAME, "SystemProductName");
        assert_eq!(TRANSLATION_BLOCK, r"\VarFileInfo\Translation");
        assert_eq!(FILE_VERSION, "FileVersion");
        assert_eq!(PRODUCT_VERSION, "ProductVersion");
        assert_eq!(PRODUCT_NAME, "ProductName");
    }

    #[test]
    fn a_string_block_spells_the_first_translation_table_entry() {
        assert_eq!(
            string_block(0x0409, 0x04b0, FILE_VERSION),
            r"\StringFileInfo\040904b0\FileVersion"
        );
        assert_eq!(
            string_block(0x0804, 0x04e4, PRODUCT_NAME),
            r"\StringFileInfo\080404e4\ProductName"
        );
    }

    #[test]
    fn wide_strings_stop_at_the_nul_terminator() {
        let terminated: Vec<u16> = "OptiPlex 7090"
            .encode_utf16()
            .chain(once(0))
            .chain("tail".encode_utf16())
            .collect();
        assert_eq!(string_from_wide(&terminated), "OptiPlex 7090");
        assert_eq!(string_from_wide(&[0]), "");
        assert_eq!(string_from_wide(&[]), "");
    }

    #[test]
    fn the_build_number_is_the_last_part_of_the_file_version() {
        assert_eq!(last_version_part("1.2.3.4"), "4");
        assert_eq!(last_version_part("6.3"), "3");
        assert_eq!(last_version_part("0.0.1"), "1");
        assert_eq!(last_version_part("0.1.0-dev"), "0-dev");
        assert_eq!(last_version_part(""), "");
        assert_eq!(last_version_part("1,2,3"), "1,2,3");
    }

    #[test]
    fn the_translation_table_reduces_to_its_first_entry() {
        assert_eq!(
            first_translation(&[0x09, 0x04, 0xe4, 0x04]),
            Some((0x0409, 1252))
        );
        assert_eq!(first_translation(&[]), None);
        assert_eq!(first_translation(&[0x09, 0x04]), None);
        assert_eq!(first_translation(&[0x09, 0x04, 0xe4]), None);
    }

    #[test]
    fn app_name_falls_back_to_the_exe_stem_when_product_name_is_missing() {
        let exe = Path::new(r"C:\Program Files\NSH\nsh app.exe");
        assert_eq!(app_name("NSH App", exe), "NSH App");
        assert_eq!(app_name("", exe), "nsh app");
        assert_eq!(app_name("", Path::new("app.exe")), "app");
    }

    #[test]
    fn package_name_is_the_exe_file_name_without_extension() {
        assert_eq!(file_stem(Path::new(r"C:\Program Files\NSH\app.exe")), "app");
        assert_eq!(file_stem(Path::new("nsh.exe")), "nsh");
    }

    #[test]
    fn an_unknown_os_info_answer_is_all_zeros() {
        let version = OsVersion::from_os_info(&os_info::Info::unknown());
        assert_eq!(version.major, 0);
        assert_eq!(version.minor, 0);
        assert_eq!(version.full, None);
    }
}
