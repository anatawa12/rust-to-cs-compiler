#[derive(PartialEq, Eq)]
pub enum Result<T, E> {
    Ok(T),
    Err(E),
}

impl<T, E> Result<T, E> {
    // fake: the references are erased in C#, as `Option::as_ref`
    pub fn as_ref(self) -> Result<T, E> {
        self
    }

    pub fn as_mut(self) -> Result<T, E> {
        self
    }

    pub fn is_ok(&self) -> bool {
        matches!(self, Self::Ok(_))
    }

    pub fn is_err(&self) -> bool {
        matches!(self, Self::Err(_))
    }

    pub fn ok(self) -> Option<T> {
        match self {
            Self::Ok(t) => Some(t),
            Self::Err(_) => None,
        }
    }

    pub fn err(self) -> Option<E> {
        match self {
            Self::Ok(_) => None,
            Self::Err(e) => Some(e),
        }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Result<U, E> {
        match self {
            Self::Ok(t) => Result::Ok(f(t)),
            Self::Err(e) => Result::Err(e),
        }
    }

    pub fn map_err<U>(self, f: impl FnOnce(E) -> U) -> Result<T, U> {
        match self {
            Self::Ok(t) => Result::Ok(t),
            Self::Err(e) => Result::Err(f(e)),
        }
    }

    pub fn and_then<U>(self, f: impl FnOnce(T) -> Result<U, E>) -> Result<U, E> {
        match self {
            Self::Ok(t) => f(t),
            Self::Err(e) => Result::Err(e),
        }
    }

    pub fn unwrap(self) -> T
    where
        E: crate::fmt::Debug,
    {
        match self {
            Self::Ok(t) => t,
            Self::Err(e) => unwrap_failed("called `Result::unwrap()` on an `Err` value", &e),
        }
    }

    pub fn unwrap_err(self) -> E
    where
        T: crate::fmt::Debug,
    {
        match self {
            Self::Ok(t) => unwrap_failed("called `Result::unwrap_err()` on an `Ok` value", &t),
            Self::Err(e) => e,
        }
    }

    pub fn unwrap_or(self, default: T) -> T {
        match self {
            Self::Ok(t) => t,
            Self::Err(_) => default,
        }
    }

    pub fn unwrap_or_default(self) -> T
    where
        T: crate::default::Default,
    {
        match self {
            Result::Ok(v) => v,
            Result::Err(_) => T::default(),
        }
    }

    pub fn unwrap_or_else(self, f: impl FnOnce(E) -> T) -> T {
        match self {
            Self::Ok(t) => t,
            Self::Err(e) => f(e),
        }
    }
}

/// Panics with `msg: {error:?}`. Returns `R` instead of `!`, which C# cannot express.
#[cfg_attr(r2cs, r2cs_native)]
fn unwrap_failed<R>(_msg: &str, _error: &dyn crate::fmt::Debug) -> R {
    panic!()
}

impl<T, E> Result<Result<T, E>, E> {
    pub fn flatten(self) -> Result<T, E> {
        match self {
            Result::Ok(inner) => inner,
            Result::Err(error) => Result::Err(error),
        }
    }
}

// collects the `Ok` values until the first `Err`; the iterator adapter is hand-written
// (`Core/CollectImpls.cs`)
#[cfg_attr(r2cs, r2cs_native)]
impl<T, E, V: crate::iter::traits::collect::FromIterator<T>>
    crate::iter::traits::collect::FromIterator<Result<T, E>> for Result<V, E>
{
    fn from_iter<I: IntoIterator<Item = Result<T, E>>>(_iter: I) -> Result<V, E> {
        loop {}
    }
}
