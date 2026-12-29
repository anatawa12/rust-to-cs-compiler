//! How the errors of the functions that throw (see `CodeGenerator::throws`) are thrown and caught
//! in C#.

use crate::codegen::CodeGenerator;

/// The C# form of an error type, as it is thrown.
pub enum CsError {
    /// Has no value (`!`, `Infallible`)
    Never,
    /// The C# type is an exception, thrown as it is. `io::Error` is `System.Exception`, which has
    /// a filter to catch only the exceptions of IO.
    Exception { ty: String, filter: Option<&'static str> },
    /// Another type, carried by `RustError<E>`
    Value { ty: String },
    /// A type parameter, which can be either of them: the runtime looks at the type
    Param { ty: String },
}

impl<'db> CodeGenerator<'db> {
    pub fn cs_error(&self, error: &hir::Type<'db>) -> CsError {
        let ty = self.rust_type_to_cs(error);
        let name = ty.trim_start_matches("global::");
        if error.is_never() || name == "Never" || name == "r2CsRuntime.Never" {
            CsError::Never
        } else if name == "System.Exception" {
            CsError::Exception { ty, filter: Some("r2CsRuntime.IoError.Is") }
        } else if name.ends_with("Exception") {
            CsError::Exception { ty, filter: None }
        } else if (name.starts_with("P_") || name.starts_with("A_"))
            && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        {
            CsError::Param { ty }
        } else {
            CsError::Value { ty }
        }
    }

    /// The C# before and after the value, to `throw` the error.
    pub fn thrown_cs(&self, error: &hir::Type<'db>) -> (String, &'static str) {
        match self.cs_error(error) {
            CsError::Exception { .. } => (String::new(), ""),
            CsError::Value { ty } => (format!("new r2CsRuntime.RustError<{ty}>("), ")"),
            CsError::Never | CsError::Param { .. } => ("r2CsRuntime.RustError.Of(".into(), ")"),
        }
    }
}
