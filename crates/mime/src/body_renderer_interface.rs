//! Port of Symfony\Component\Mime\BodyRendererInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime BodyRendererInterface.php

use crate::exception::Result;
use crate::message::AnyMessage;

/// `interface BodyRendererInterface`: renders the body of a message
/// (twig-bridge's `BodyRenderer` renders a `TemplatedEmail`).
pub trait BodyRendererInterface: Send + Sync {
    /// `render($message)`.
    ///
    /// # Errors
    ///
    /// What the renderer throws.
    fn render(&self, message: &mut AnyMessage) -> Result<()>;
}
