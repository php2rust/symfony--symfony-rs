//! Tests of `Symfony\Bridge\Twig\Mime`.
//!
//! Upstream: none

pub mod body_renderer_test;
mod notification_email_recorded;
mod notification_email_test;
mod templated_email_test;
mod wrapped_templated_email_test;

/// The compiled templates of the tests (build.rs).
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::absolute_paths,
    reason = "build.rs output (compiled Twig templates)"
)]
pub mod generated {
    /// BodyRendererTest's `ArrayLoader` templates.
    pub mod array {
        include!(concat!(env!("OUT_DIR"), "/mime_array_templates.rs"));
    }

    /// WrappedTemplatedEmailTest's template files.
    pub mod files {
        include!(concat!(env!("OUT_DIR"), "/mime_file_templates.rs"));
    }
}
