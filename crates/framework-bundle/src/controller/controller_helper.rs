//! Port of Symfony\Bundle\FrameworkBundle\Controller\ControllerHelper.php:
//! the methods of `AbstractController` as public methods of a service
//! built with a service locator. Upstream keeps a copy of every method
//! (`ControllerHelperTest::testSync` checks that the copies match); here
//! the helper derefs to the one [`AbstractController`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Controller/ControllerHelper.php

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use symfony_dependency_injection::container_interface::ContainerInterface;

use super::abstract_controller::AbstractController;

/// `Symfony\Bundle\FrameworkBundle\Controller\ControllerHelper`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Controller\\ControllerHelper";

/// `ControllerHelper`.
#[derive(Clone)]
pub struct ControllerHelper(AbstractController);

impl std::fmt::Debug for ControllerHelper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ControllerHelper").finish_non_exhaustive()
    }
}

impl ControllerHelper {
    /// `new ControllerHelper($container)`.
    #[must_use]
    pub fn new(container: Arc<dyn ContainerInterface>) -> Self {
        Self::with_class(CLASS, container)
    }

    /// The helper of a subclass `class` (`static::class`).
    #[must_use]
    pub fn with_class(class: &str, container: Arc<dyn ContainerInterface>) -> Self {
        let mut controller = AbstractController::new(class);
        controller.set_container(container);
        Self(controller)
    }

    /// `getSubscribedServices()`: the same as `AbstractController`'s.
    #[must_use]
    pub fn get_subscribed_services() -> Vec<(&'static str, String)> {
        AbstractController::get_subscribed_services()
    }
}

impl Deref for ControllerHelper {
    type Target = AbstractController;

    fn deref(&self) -> &AbstractController {
        &self.0
    }
}

impl DerefMut for ControllerHelper {
    fn deref_mut(&mut self) -> &mut AbstractController {
        &mut self.0
    }
}
