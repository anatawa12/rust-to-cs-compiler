/// Any exception of .NET's IO in C# (`IoError.Is`), or the `IoErrorException` that `new` makes
/// (`dotnet/r2CsRuntime/Core/IoError.cs`). The fields are for Rust only.
#[cfg_attr(r2cs, r2cs_cs_type = "System.Exception")]
pub struct Error {
    kind: ErrorKind,
    message: String,
}

impl Error {
    // TODO: keep the error, for `get_ref` and `into_inner`
    pub fn new<E>(kind: ErrorKind, error: E) -> Error
    where
        E: Into<Box<dyn std::error::Error + Send + Sync>>,
    {
        let error: Box<dyn std::error::Error + Send + Sync> = error.into();
        Error::with_message(kind, error.to_string())
    }

    #[cfg_attr(r2cs, r2cs_cs = "new r2CsRuntime.IoErrorException({kind}, {message}.ToString())")]
    fn with_message(kind: ErrorKind, message: String) -> Error {
        Error { kind, message }
    }

    pub fn other<E>(error: E) -> Error
    where
        E: Into<Box<dyn std::error::Error + Send + Sync>>,
    {
        Error::new(ErrorKind::Other, error)
    }

    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.IoError.Kind({self})")]
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.Helpers.Str({self}.Message)")]
    fn message(&self) -> &str {
        &self.message
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Copy, PartialEq, Eq)]
pub enum ErrorKind {
    NotFound,
    PermissionDenied,
    AlreadyExists,
    IsADirectory,
    Interrupted,
    WriteZero,
    InvalidInput,
    InvalidData,
    UnexpectedEof,
    Unsupported,
    Other,
}

impl Clone for ErrorKind {
    fn clone(&self) -> Self {
        *self
    }
}

impl std::fmt::Debug for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Error {}
