use std::fmt;

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    NotAvailable,
    Backend,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", .kind.message())]
pub struct DeviceInfoError {
    kind: ErrorKind,
    status: Option<i64>,
}

impl DeviceInfoError {
    pub fn new(kind: ErrorKind) -> Self {
        Self { kind, status: None }
    }

    #[must_use]
    pub fn with_status(mut self, status: i64) -> Self {
        self.status = Some(status);
        self
    }

    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    pub fn status(&self) -> Option<i64> {
        self.status
    }

    pub fn code(&self) -> &'static str {
        self.kind.code()
    }
}

impl ErrorKind {
    pub fn code(self) -> &'static str {
        match self {
            ErrorKind::NotAvailable => "ERR_DEVICE_INFO_NOT_AVAILABLE",
            ErrorKind::Backend => "ERR_DEVICE_INFO_BACKEND",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            ErrorKind::NotAvailable => "Device information is not available on this platform.",
            ErrorKind::Backend => "The platform's device information service failed.",
        }
    }
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_maps_to_its_stable_code() {
        for (kind, code) in [
            (ErrorKind::NotAvailable, "ERR_DEVICE_INFO_NOT_AVAILABLE"),
            (ErrorKind::Backend, "ERR_DEVICE_INFO_BACKEND"),
        ] {
            assert_eq!(kind.code(), code);
            assert_eq!(DeviceInfoError::new(kind).code(), code);
            assert_eq!(kind.to_string(), code);
        }
    }

    #[test]
    fn every_kind_maps_to_its_message() {
        for (kind, message) in [
            (
                ErrorKind::NotAvailable,
                "Device information is not available on this platform.",
            ),
            (
                ErrorKind::Backend,
                "The platform's device information service failed.",
            ),
        ] {
            assert_eq!(kind.message(), message);
            assert_eq!(DeviceInfoError::new(kind).to_string(), message);
        }
    }

    #[test]
    fn a_status_travels_with_the_error() {
        assert_eq!(DeviceInfoError::new(ErrorKind::Backend).status(), None);
        let error = DeviceInfoError::new(ErrorKind::Backend).with_status(-2);
        assert_eq!(error.kind(), ErrorKind::Backend);
        assert_eq!(error.status(), Some(-2));
    }
}
