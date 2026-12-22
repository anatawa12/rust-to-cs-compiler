// Only the types vrc-get-vpm uses. The processes are run by the hand-written
// `tokio::process::Command` (dotnet/r2CsRuntime/Tokio/Process.cs), which makes these.

use excore::fmt;

#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ExitStatus {
    /// The exit code, `None` when the process was ended by a signal.
    code: Option<i32>,
}

impl ExitStatus {
    pub fn success(&self) -> bool {
        self.code == Some(0)
    }

    pub fn code(&self) -> Option<i32> {
        self.code
    }
}

impl fmt::Debug for ExitStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ExitStatus(")?;
        match self.code {
            Some(code) => fmt::Display::fmt(&code, f)?,
            None => f.write_str("signal")?,
        }
        f.write_str(")")
    }
}

impl fmt::Display for ExitStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.code {
            Some(code) => {
                f.write_str("exit status: ")?;
                fmt::Display::fmt(&code, f)
            }
            None => f.write_str("terminated by a signal"),
        }
    }
}

pub struct Output {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}
