use crate::fmt::{Debug, Display};
use crate::option::Option::{self, None};

pub trait Error: Debug + Display {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        None
    }

    // deprecated in the real core, with the same defaults
    fn description(&self) -> &str {
        "description() is deprecated; use Display"
    }

    fn cause(&self) -> Option<&dyn Error> {
        self.source()
    }
}

impl Error for crate::fmt::Error {}
