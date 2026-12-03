//! A stand-in for Zed's `ztracing` crate, which is GPL-3.0-or-later.
//!
//! The vendored gpui and sum_tree mark hot functions with
//! `#[ztracing::instrument]` for Zed's Tracy profiling. Zed only records
//! anything when built with `--cfg ztracing`; every other build compiles the
//! calls away. Linking the real crate would still make the browser a GPL-3
//! combined work, so this crate offers the same call surface, written from
//! scratch, and does nothing. Spans are zero-sized and events vanish.

pub use tracing::{field, Level};
pub use ztracing_stub_macro::instrument;

/// Profiling is never on in this build, so there is nothing to set up. Kept so
/// code that calls `ztracing::init()` at startup still compiles.
pub fn init() {}

/// A span that records nothing. Mirrors the parts of `tracing::Span` that
/// callers use, so `let _guard = span.enter();` and `span.record(...)` still
/// compile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span;

impl Span {
    pub fn current() -> Self {
        Span
    }

    pub fn none() -> Self {
        Span
    }

    /// Returns a guard so callers can keep the `let _guard = ...` shape that
    /// the real API needs to hold a span open.
    pub fn enter(&self) -> Entered<'_> {
        Entered { _span: self }
    }

    pub fn in_scope<T>(&self, f: impl FnOnce() -> T) -> T {
        f()
    }

    pub fn record<Q: ?Sized, V>(&self, _field: &Q, _value: V) -> &Self {
        self
    }

    pub fn is_disabled(&self) -> bool {
        true
    }
}

/// What `Span::enter` hands back. Dropping it does nothing.
#[derive(Debug)]
#[must_use = "a span is only entered while its guard is alive"]
pub struct Entered<'a> {
    _span: &'a Span,
}

/// `span!(Level::INFO, "name", field = value)` and friends. The arguments are
/// never evaluated, just as with tracing when a level is disabled.
#[macro_export]
macro_rules! span {
    ($($args:tt)*) => {
        $crate::Span::none()
    };
}

#[macro_export]
macro_rules! trace_span {
    ($($args:tt)*) => {
        $crate::Span::none()
    };
}

#[macro_export]
macro_rules! debug_span {
    ($($args:tt)*) => {
        $crate::Span::none()
    };
}

#[macro_export]
macro_rules! info_span {
    ($($args:tt)*) => {
        $crate::Span::none()
    };
}

#[macro_export]
macro_rules! warn_span {
    ($($args:tt)*) => {
        $crate::Span::none()
    };
}

#[macro_export]
macro_rules! error_span {
    ($($args:tt)*) => {
        $crate::Span::none()
    };
}

/// `event!(Level::INFO, ...)`: records nothing, evaluates nothing.
#[macro_export]
macro_rules! event {
    ($($args:tt)*) => {
        ()
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Holder;

    impl Holder {
        #[instrument(skip_all)]
        fn doubled(&self, x: u32) -> u32 {
            x * 2
        }
    }

    #[instrument(skip_all, name = "free", fields(answer = 42))]
    fn free(x: u32) -> u32 {
        x + 1
    }

    #[test]
    fn instrumented_functions_behave_as_written() {
        assert_eq!(Holder.doubled(21), 42);
        assert_eq!(free(41), 42);
    }

    #[test]
    fn span_macros_accept_tracing_syntax_without_evaluating_it() {
        let evaluated = Cell::new(false);
        let touch = || {
            evaluated.set(true);
            1
        };
        let span = info_span!("work", id = touch(), ?evaluated);
        let _guard = span.enter();
        span.record("id", 2);
        let _ = span!(Level::TRACE, "raw", x = %touch());
        let _ = trace_span!("t");
        let _ = debug_span!("d");
        let _ = warn_span!("w");
        let _ = error_span!("e", later = field::Empty);
        event!(Level::INFO, value = touch(), "message {}", touch());
        assert!(!evaluated.get());
        assert_eq!(touch(), 1);
        let _ = (Level::INFO, field::Empty);
        assert!(Span::current().is_disabled());
        assert_eq!(span.in_scope(|| 7), 7);
        init();
    }
}
