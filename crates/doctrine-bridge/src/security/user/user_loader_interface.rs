//! Port of `UserLoaderInterface`: the interface an entity repository
//! implements to load the user of an `EntityUserProvider` itself.
//!
//! A repository is the ORM's `EntityRepository` of a declared repository
//! class (`php_reflection`); the class implements this interface, and
//! the `loadUserByIdentifier()` method is registered with
//! `register_repository_method()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Security/User/UserLoaderInterface.php

/// `UserLoaderInterface::class`.
pub const USER_LOADER_INTERFACE: &str =
    "Symfony\\Bridge\\Doctrine\\Security\\User\\UserLoaderInterface";
