use std::{
    future::ready,
    panic::{AssertUnwindSafe, catch_unwind},
};

use jni::{
    Env, JavaVM, jni_sig,
    objects::{JByteArray, JObject, JObjectArray, JString, JValue},
    strings::JNIString,
    sys::jint,
};

use crate::{
    backend::{Backend, BackendFuture},
    error::{DeviceInfoError, ErrorKind},
    info::{AppInfo, Model, OsVersion},
    platform::hex_uppercase,
};

pub(crate) struct NativeBackend;

const BUILD_CLASS: &str = "android/os/Build";
const MODEL_FIELD: &str = "MODEL";
const VERSION_CLASS: &str = "android/os/Build$VERSION";
const SDK_INT_FIELD: &str = "SDK_INT";
const RELEASE_FIELD: &str = "RELEASE";
const GET_PACKAGE_MANAGER: &str = "getPackageManager";
const GET_PACKAGE_NAME: &str = "getPackageName";
const GET_PACKAGE_INFO: &str = "getPackageInfo";
const VERSION_NAME_FIELD: &str = "versionName";
const VERSION_CODE_FIELD: &str = "versionCode";
const LONG_VERSION_CODE: &str = "getLongVersionCode";
const APPLICATION_INFO_FIELD: &str = "applicationInfo";
const LOAD_LABEL: &str = "loadLabel";
const TO_STRING: &str = "toString";
const GET_INSTALL_SOURCE_INFO: &str = "getInstallSourceInfo";
const INITIATING_PACKAGE_NAME: &str = "getInitiatingPackageName";
const GET_INSTALLER_PACKAGE_NAME: &str = "getInstallerPackageName";
const SIGNING_INFO_FIELD: &str = "signingInfo";
const HAS_MULTIPLE_SIGNERS: &str = "hasMultipleSigners";
const APK_CONTENTS_SIGNERS: &str = "getApkContentsSigners";
const SIGNING_CERTIFICATE_HISTORY: &str = "getSigningCertificateHistory";
const SIGNATURES_FIELD: &str = "signatures";
const TO_BYTE_ARRAY: &str = "toByteArray";
const MESSAGE_DIGEST_CLASS: &str = "java/security/MessageDigest";
const GET_INSTANCE: &str = "getInstance";
const DIGEST: &str = "digest";
const SHA256: &str = "SHA-256";
const GET_SIGNATURES: jint = 0x0000_0040;
const GET_SIGNING_CERTIFICATES: jint = 0x0800_0000;
const SDK_P: jint = 28;
const SDK_R: jint = 30;

type SignatureArray<'local> = JObjectArray<'local, JObject<'local>>;

impl From<jni::errors::Error> for DeviceInfoError {
    fn from(_: jni::errors::Error) -> Self {
        DeviceInfoError::new(ErrorKind::Backend)
    }
}

fn assemble_os_version(sdk: jint, release: Option<String>) -> OsVersion {
    OsVersion {
        major: sdk.clamp(0, u16::MAX as jint) as u16,
        minor: 0,
        full: release,
    }
}

fn current_signer(multiple: bool, signers: usize) -> usize {
    if multiple {
        0
    } else {
        signers.saturating_sub(1)
    }
}

fn attached<R>(
    work: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<R, DeviceInfoError>,
) -> Result<R, DeviceInfoError> {
    let context = catch_unwind(AssertUnwindSafe(ndk_context::android_context))
        .map_err(|_| DeviceInfoError::new(ErrorKind::NotAvailable))?;
    // SAFETY: ndk-context holds the process's own VM, which lives as long as the process.
    let java_vm = unsafe { JavaVM::from_raw(context.vm().cast()) };
    java_vm.attach_current_thread(|env| {
        // SAFETY: ndk-context holds a process-long global reference; the JObject only borrows it.
        let application = unsafe { JObject::from_raw(env, context.context().cast()) };
        let answer = work(env, &application);
        if answer.is_err() {
            env.exception_clear();
        }
        answer
    })
}

fn optional<R>(
    env: &mut Env<'_>,
    read: impl FnOnce(&mut Env<'_>) -> Result<R, jni::errors::Error>,
) -> Option<R> {
    match read(env) {
        Ok(value) => Some(value),
        Err(_) => {
            env.exception_clear();
            None
        }
    }
}

fn java_string(env: &mut Env<'_>, value: JObject<'_>) -> jni::errors::Result<String> {
    JString::cast_local(env, value)?.try_to_string(env)
}

fn optional_string(env: &mut Env<'_>, value: JObject<'_>) -> Option<String> {
    if value.is_null() {
        return None;
    }
    optional(env, |env| java_string(env, value))
}

fn required_string(env: &mut Env<'_>, value: JObject<'_>) -> Result<String, DeviceInfoError> {
    if value.is_null() {
        return Ok(String::new());
    }
    Ok(java_string(env, value)?)
}

fn sdk_int(env: &mut Env<'_>) -> Result<jint, DeviceInfoError> {
    Ok(env
        .get_static_field(
            JNIString::new(VERSION_CLASS),
            JNIString::new(SDK_INT_FIELD),
            jni_sig!("I"),
        )?
        .i()?)
}

fn device_model(env: &mut Env<'_>) -> Result<Model, DeviceInfoError> {
    let model: JObject<'_> = env
        .get_static_field(
            JNIString::new(BUILD_CLASS),
            JNIString::new(MODEL_FIELD),
            jni_sig!("Ljava/lang/String;"),
        )?
        .l()?;
    Ok(Model {
        identifier: optional_string(env, model),
        name: None,
    })
}

fn os_version(env: &mut Env<'_>) -> Result<OsVersion, DeviceInfoError> {
    let sdk = sdk_int(env)?;
    let release: JObject<'_> = env
        .get_static_field(
            JNIString::new(VERSION_CLASS),
            JNIString::new(RELEASE_FIELD),
            jni_sig!("Ljava/lang/String;"),
        )?
        .l()?;
    Ok(assemble_os_version(sdk, optional_string(env, release)))
}

fn version_code(env: &mut Env<'_>, info: &JObject<'_>) -> Result<String, DeviceInfoError> {
    if sdk_int(env)? >= SDK_P {
        Ok(env
            .call_method(
                info,
                JNIString::new(LONG_VERSION_CODE),
                jni_sig!("()J"),
                &[],
            )?
            .j()?
            .to_string())
    } else {
        Ok(env
            .get_field(info, JNIString::new(VERSION_CODE_FIELD), jni_sig!("I"))?
            .i()?
            .to_string())
    }
}

fn load_label(
    env: &mut Env<'_>,
    info: &JObject<'_>,
    package_manager: &JObject<'_>,
) -> Result<String, DeviceInfoError> {
    let application_info: JObject<'_> = env
        .get_field(
            info,
            JNIString::new(APPLICATION_INFO_FIELD),
            jni_sig!("Landroid/content/pm/ApplicationInfo;"),
        )?
        .l()?;
    if application_info.is_null() {
        return Ok(String::new());
    }
    let label: JObject<'_> = env
        .call_method(
            &application_info,
            JNIString::new(LOAD_LABEL),
            jni_sig!("(Landroid/content/pm/PackageManager;)Ljava/lang/CharSequence;"),
            &[JValue::Object(package_manager)],
        )?
        .l()?;
    if label.is_null() {
        return Ok(String::new());
    }
    let text: JObject<'_> = env
        .call_method(
            &label,
            JNIString::new(TO_STRING),
            jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    required_string(env, text)
}

fn installer_package(
    env: &mut Env<'_>,
    sdk: jint,
    package_manager: &JObject<'_>,
    package_name: &str,
) -> Option<String> {
    optional(env, |env| {
        let package: JObject<'_> = env.new_string(package_name)?.into();
        let name: JObject<'_> = if sdk >= SDK_R {
            let source: JObject<'_> = env
                .call_method(
                    package_manager,
                    JNIString::new(GET_INSTALL_SOURCE_INFO),
                    jni_sig!("(Ljava/lang/String;)Landroid/content/pm/InstallSourceInfo;"),
                    &[JValue::Object(&package)],
                )?
                .l()?;
            env.call_method(
                &source,
                JNIString::new(INITIATING_PACKAGE_NAME),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?
        } else {
            env.call_method(
                package_manager,
                JNIString::new(GET_INSTALLER_PACKAGE_NAME),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&package)],
            )?
            .l()?
        };
        java_string(env, name)
    })
}

fn certificate_bytes(
    env: &mut Env<'_>,
    sdk: jint,
    package_manager: &JObject<'_>,
    package_name: &str,
) -> Option<Vec<u8>> {
    optional(env, |env| {
        let package: JObject<'_> = env.new_string(package_name)?.into();
        let flags = if sdk >= SDK_P {
            GET_SIGNING_CERTIFICATES
        } else {
            GET_SIGNATURES
        };
        let info: JObject<'_> = env
            .call_method(
                package_manager,
                JNIString::new(GET_PACKAGE_INFO),
                jni_sig!("(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;"),
                &[JValue::Object(&package), JValue::Int(flags)],
            )?
            .l()?;
        let mut multiple = false;
        let certificates: JObject<'_> = if sdk >= SDK_P {
            let signing_info: JObject<'_> = env
                .get_field(
                    &info,
                    JNIString::new(SIGNING_INFO_FIELD),
                    jni_sig!("Landroid/content/pm/SigningInfo;"),
                )?
                .l()?;
            if signing_info.is_null() {
                return Err(jni::errors::Error::NullPtr(SIGNING_INFO_FIELD));
            }
            multiple = env
                .call_method(
                    &signing_info,
                    JNIString::new(HAS_MULTIPLE_SIGNERS),
                    jni_sig!("()Z"),
                    &[],
                )?
                .z()?;
            if multiple {
                env.call_method(
                    &signing_info,
                    JNIString::new(APK_CONTENTS_SIGNERS),
                    jni_sig!("()[Landroid/content/pm/Signature;"),
                    &[],
                )?
                .l()?
            } else {
                env.call_method(
                    &signing_info,
                    JNIString::new(SIGNING_CERTIFICATE_HISTORY),
                    jni_sig!("()[Landroid/content/pm/Signature;"),
                    &[],
                )?
                .l()?
            }
        } else {
            env.get_field(
                &info,
                JNIString::new(SIGNATURES_FIELD),
                jni_sig!("[Landroid/content/pm/Signature;"),
            )?
            .l()?
        };
        if certificates.is_null() {
            return Err(jni::errors::Error::NullPtr(SIGNATURES_FIELD));
        }
        let certificates: SignatureArray<'_> = SignatureArray::cast_local(env, certificates)?;
        let current = current_signer(multiple, certificates.len(env)?);
        let certificate = certificates.get_element(env, current)?;
        let bytes: JObject<'_> = env
            .call_method(
                &certificate,
                JNIString::new(TO_BYTE_ARRAY),
                jni_sig!("()[B"),
                &[],
            )?
            .l()?;
        if bytes.is_null() {
            return Err(jni::errors::Error::NullPtr(TO_BYTE_ARRAY));
        }
        let bytes: JByteArray<'_> = JByteArray::cast_local(env, bytes)?;
        env.convert_byte_array(bytes)
    })
}

fn sha256(env: &mut Env<'_>, bytes: &[u8]) -> jni::errors::Result<Vec<u8>> {
    let algorithm: JObject<'_> = env.new_string(SHA256)?.into();
    let digest: JObject<'_> = env
        .call_static_method(
            JNIString::new(MESSAGE_DIGEST_CLASS),
            JNIString::new(GET_INSTANCE),
            jni_sig!("(Ljava/lang/String;)Ljava/security/MessageDigest;"),
            &[JValue::Object(&algorithm)],
        )?
        .l()?;
    let input: JByteArray<'_> = env.byte_array_from_slice(bytes)?;
    let hashed: JObject<'_> = env
        .call_method(
            &digest,
            JNIString::new(DIGEST),
            jni_sig!("([B)[B"),
            &[JValue::Object(&input)],
        )?
        .l()?;
    if hashed.is_null() {
        return Err(jni::errors::Error::NullPtr(DIGEST));
    }
    let hashed: JByteArray<'_> = JByteArray::cast_local(env, hashed)?;
    env.convert_byte_array(hashed)
}

fn signing_digest(
    env: &mut Env<'_>,
    sdk: jint,
    package_manager: &JObject<'_>,
    package_name: &str,
) -> Option<String> {
    let bytes = certificate_bytes(env, sdk, package_manager, package_name)?;
    optional(env, |env| Ok(hex_uppercase(&sha256(env, &bytes)?)))
}

fn app_info(env: &mut Env<'_>, context: &JObject<'_>) -> Result<AppInfo, DeviceInfoError> {
    let package_manager: JObject<'_> = env
        .call_method(
            context,
            JNIString::new(GET_PACKAGE_MANAGER),
            jni_sig!("()Landroid/content/pm/PackageManager;"),
            &[],
        )?
        .l()?;
    let package: JObject<'_> = env
        .call_method(
            context,
            JNIString::new(GET_PACKAGE_NAME),
            jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let package_name = required_string(env, package)?;
    let package: JObject<'_> = env.new_string(&package_name)?.into();
    let info: JObject<'_> = env
        .call_method(
            &package_manager,
            JNIString::new(GET_PACKAGE_INFO),
            jni_sig!("(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;"),
            &[JValue::Object(&package), JValue::Int(0)],
        )?
        .l()?;
    let version_name: JObject<'_> = env
        .get_field(
            &info,
            JNIString::new(VERSION_NAME_FIELD),
            jni_sig!("Ljava/lang/String;"),
        )?
        .l()?;
    let version = required_string(env, version_name)?;
    let build_number = version_code(env, &info)?;
    let app_name = load_label(env, &info, &package_manager)?;
    let sdk = sdk_int(env)?;
    let installer_store = installer_package(env, sdk, &package_manager, &package_name);
    let build_signature = signing_digest(env, sdk, &package_manager, &package_name);
    Ok(AppInfo {
        app_name,
        package_name,
        version,
        build_number,
        build_signature,
        installer_store,
    })
}

impl Backend for NativeBackend {
    fn device_model(&self) -> BackendFuture<'_, Result<Model, DeviceInfoError>> {
        Box::pin(ready(attached(|env, _| device_model(env))))
    }

    fn os_version(&self) -> BackendFuture<'_, Result<OsVersion, DeviceInfoError>> {
        Box::pin(ready(attached(|env, _| os_version(env))))
    }

    fn app_info(&self) -> BackendFuture<'_, Result<AppInfo, DeviceInfoError>> {
        Box::pin(ready(attached(app_info)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_release_keys_name_the_right_fields() {
        assert_eq!(MODEL_FIELD, "MODEL");
        assert_eq!(SDK_INT_FIELD, "SDK_INT");
        assert_eq!(RELEASE_FIELD, "RELEASE");
        assert_eq!(VERSION_NAME_FIELD, "versionName");
        assert_eq!(VERSION_CODE_FIELD, "versionCode");
        assert_eq!(LONG_VERSION_CODE, "getLongVersionCode");
    }

    #[test]
    fn the_install_source_accessors_follow_the_reference() {
        assert_eq!(GET_INSTALL_SOURCE_INFO, "getInstallSourceInfo");
        assert_eq!(INITIATING_PACKAGE_NAME, "getInitiatingPackageName");
        assert_eq!(GET_INSTALLER_PACKAGE_NAME, "getInstallerPackageName");
    }

    #[test]
    fn sdk_and_release_assemble_the_version() {
        let version = assemble_os_version(34, Some("14".to_string()));
        assert_eq!(version.major, 34);
        assert_eq!(version.minor, 0);
        assert_eq!(version.full.as_deref(), Some("14"));

        let missing = assemble_os_version(-1, None);
        assert_eq!(missing.major, 0);
        assert_eq!(missing.minor, 0);
        assert_eq!(missing.full, None);
    }

    #[test]
    fn signature_digests_format_as_upper_case_hex() {
        assert_eq!(hex_uppercase(&[0xde, 0xad, 0xbe, 0xef]), "DEADBEEF");
        assert_eq!(hex_uppercase(&[0x00, 0x0f, 0xa5]), "000FA5");
        assert_eq!(hex_uppercase(&[]), "");
    }

    #[test]
    fn the_current_certificate_is_the_last_of_the_history() {
        assert_eq!(current_signer(false, 1), 0);
        assert_eq!(current_signer(false, 3), 2);
        assert_eq!(current_signer(true, 2), 0);
        assert_eq!(current_signer(false, 0), 0);
    }

    #[test]
    fn the_signing_accessors_are_the_java_method_names() {
        assert_eq!(APK_CONTENTS_SIGNERS, "getApkContentsSigners");
        assert_eq!(SIGNING_CERTIFICATE_HISTORY, "getSigningCertificateHistory");
    }

    #[test]
    fn package_flags_and_api_levels_match_the_framework() {
        assert_eq!(GET_SIGNATURES, 0x0000_0040);
        assert_eq!(GET_SIGNING_CERTIFICATES, 0x0800_0000);
        assert_eq!(SDK_P, 28);
        assert_eq!(SDK_R, 30);
    }
}
