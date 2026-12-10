//! Port of Symfony\Component\DependencyInjection\Config\*.php: the
//! resource that tracks container parameters, and its checker.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Config/ContainerParametersResource.php Config/ContainerParametersResourceChecker.php

pub mod container_parameters_resource;
pub mod container_parameters_resource_checker;
pub mod run_time;

pub use container_parameters_resource::ContainerParametersResource;
pub use container_parameters_resource_checker::ContainerParametersResourceChecker;
