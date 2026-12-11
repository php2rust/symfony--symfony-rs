//! Port of Symfony\Component\RateLimiter\Policy\ResetLimiterTrait.php.
//!
//! The lock the trait acquires around the delete is symfony/lock's, which
//! is not ported: limiters here take no lock (see the crate README).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Policy/ResetLimiterTrait.php

use crate::exception::Error;
use crate::storage::storage_interface::StorageInterface;

/// `reset()`: deletes the limiter's state.
pub(crate) fn reset(storage: &dyn StorageInterface, id: &str) -> Result<(), Error> {
    storage.delete(id)
}
