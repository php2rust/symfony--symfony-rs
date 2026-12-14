//! `Symfony\Bridge\Twig\Mime`: e-mails rendered from Twig templates.
//!
//! A `TemplatedEmail` is a `symfony_mime::Email` whose subclass state is a
//! [`TemplatedEmail`]; the [`TemplatedEmailExt`] methods are its PHP
//! methods. [`BodyRenderer`] renders it with an environment that a
//! [`TwigEnvironment`] gives on the rendering thread (php2rust's Twig is
//! not `Send`).
//!
//! Upstream: none

pub mod body_renderer;
pub mod templated_email;
pub mod wrapped_templated_email;

pub use body_renderer::{BodyRenderer, EnvironmentFn, TwigEnvironment};
pub use templated_email::{TemplatedEmail, TemplatedEmailExt};
pub use wrapped_templated_email::WrappedTemplatedEmail;
