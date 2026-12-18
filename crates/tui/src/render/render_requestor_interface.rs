//! `Symfony\Component\Tui\Render\RenderRequestorInterface`: what widgets
//! and the focus manager ask for a render through.
//!
//! Upstream: symfony/tui Render/RenderRequestorInterface.php

/// `RenderRequestorInterface`.
pub trait RenderRequestorInterface {
    /// Request a render on the next tick; `force` repaints everything.
    fn request_render(&self, force: bool);

    /// Render now if a render was requested.
    ///
    /// # Errors
    ///
    /// What the render throws.
    fn process_render(&self) -> crate::Result<()>;
}
