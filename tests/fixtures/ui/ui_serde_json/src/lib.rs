//! With `--serde-json`, a `#[derive(Deserialize)]` that the transpiler does not write itself is an
//! error, not the transpiled expansion of serde_derive (much larger).

use serde::Deserialize;

#[derive(Deserialize)]
pub struct Supported {
    #[serde(default, alias = "n")]
    pub name: String,
}

#[derive(Deserialize)] //~ ERROR r2cs_unsupported_serde_derive
#[serde(default)]
pub struct ContainerDefault {
    pub name: String,
}

#[derive(Deserialize)] //~ ERROR r2cs_unsupported_serde_derive
pub struct Generic<T> {
    pub value: T,
}

#[derive(Deserialize)] //~ ERROR r2cs_unsupported_serde_derive
#[serde(tag = "type")]
pub enum Tagged {
    A,
}

#[derive(Deserialize)] //~ ERROR r2cs_unsupported_serde_derive
pub enum StructVariant {
    A { value: u32 },
}

#[derive(Deserialize)] //~ ERROR r2cs_unsupported_serde_derive
pub struct NewtypeWithAttr(#[serde(borrow)] pub std::borrow::Cow<'static, str>);

pub fn parse() -> Supported {
    serde_json::from_str("{}").unwrap()
}
