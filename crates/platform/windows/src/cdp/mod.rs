//! CDP runtime 通道。

pub mod errors;
mod http;
mod json;
#[cfg(any(windows, test))]
pub(crate) use json::{JsonValue, parse};
#[cfg(all(test, windows))]
pub(crate) use json::{empty_object, encode, object, string, unsigned};
pub mod runtime;
mod websocket;
