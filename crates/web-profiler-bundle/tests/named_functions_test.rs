//! Each filter and function of the extensions has its Rust function in
//! `named_functions()`, so a template that is read at run time can use it.
//!
//! Upstream: none

use std::sync::Mutex;

use rstest::rstest;
use symfony_error_handler::error_renderer::file_link_formatter::FileLinkFormatter;
use symfony_web_profiler_bundle::profiler::code_extension::{CodeExtension, FileLinkFormat};
use symfony_web_profiler_bundle::twig::web_profiler_extension::WebProfilerExtension;
use twig::extension::Extension;
use twig::interpreter::functions::missing;

fn code() -> CodeExtension {
    let format = FileLinkFormat::Formatter(Mutex::new(FileLinkFormatter::new(None)));
    CodeExtension::new(format, b"", "UTF-8")
}

#[rstest]
#[case::code(code())]
#[case::web_profiler(WebProfilerExtension::new(None))]
fn each_callable_has_a_function(#[case] extension: impl Extension) {
    assert_eq!(missing(&extension), Vec::<String>::new());
}
