//! Port of Symfony\Bundle\FrameworkBundle\Controller\RedirectController.php:
//! the old name of routing's `RedirectController`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Controller/RedirectController.php

pub use symfony_routing::controller::redirect_controller::{
    Error, IgnoreAttributes, RedirectController,
};

/// `RedirectController::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Controller\\RedirectController";
