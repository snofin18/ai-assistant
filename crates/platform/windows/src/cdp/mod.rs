//! CDP runtime 通道。

pub mod errors;
mod http;
mod json;
#[cfg(all(test, windows))]
pub(crate) use json::empty_object;
#[cfg(any(windows, test))]
pub(crate) use json::{JsonValue, encode, object, parse, string, unsigned};
pub mod runtime;
mod websocket;
