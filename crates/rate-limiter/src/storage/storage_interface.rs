//! Port of Symfony\Component\RateLimiter\Storage\StorageInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Storage/StorageInterface.php

use crate::exception::Error;
use crate::limiter_interface::State;

/// Where limiters keep their states. A fetched state is a copy (PHP
/// stores states serialized or in a cache pool): a limiter changes it and
/// saves it again.
pub trait StorageInterface: Send + Sync {
    fn save(&self, limiter_state: &State) -> Result<(), Error>;

    fn fetch(&self, limiter_state_id: &str) -> Result<Option<State>, Error>;

    fn delete(&self, limiter_state_id: &str) -> Result<(), Error>;
}
