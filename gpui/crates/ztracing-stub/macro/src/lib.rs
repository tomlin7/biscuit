//! The attribute half of the `ztracing` stand-in. An attribute macro has to
//! live in a proc-macro crate, so this is its own package.

use proc_macro::TokenStream;

/// Accepts whatever arguments `tracing::instrument` would (`skip_all`,
/// `name = ...`, `fields(...)`, ...) and returns the item untouched, so an
/// instrumented function compiles to exactly the function it was before.
#[proc_macro_attribute]
pub fn instrument(_args: TokenStream, item: TokenStream) -> TokenStream {
    item
}
