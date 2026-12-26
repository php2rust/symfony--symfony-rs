//! Port of Symfony\Component\Cache\Adapter\RedisAdapter.php (feature
//! `redis`): an [`AbstractAdapter`] over a Redis connection
//! ([`RedisConnection`]), one key per item.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/RedisAdapter.php

use std::sync::Arc;

use psr_cache::Throwable;

use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::marshaller::{DefaultMarshaller, MarshallerInterface};
use crate::redis_trait::{RedisConnection, RedisStorage};
use crate::value_wrapper::Packed;

/// `RedisAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\RedisAdapter";

/// `RedisAdapter`: an [`AbstractAdapter`] over Redis.
pub type RedisAdapter = AbstractAdapter<RedisStorage>;

impl AbstractAdapter<RedisStorage> {
    /// `new RedisAdapter($redis, $namespace, $defaultLifetime,
    /// $marshaller)`.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a namespace with a
    /// character other than `[-+_.A-Za-z0-9]`.
    pub fn create(
        redis: RedisConnection,
        namespace: &[u8],
        default_lifetime: i64,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        let adapter = Self::new(
            RedisStorage {
                redis: redis.without_predis_exceptions(),
                marshaller: marshaller.unwrap_or_else(|| Arc::new(DefaultMarshaller::default())),
            },
            namespace,
            default_lifetime,
        )?;
        RedisStorage::check_namespace(namespace)?;
        Ok(adapter)
    }
}

impl RedisStorage {
    /// `$this->redis`.
    pub fn connection(&self) -> &RedisConnection {
        &self.redis
    }
}

impl Backend for RedisStorage {
    const CLASS: &'static str = CLASS;

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        Self::do_fetch(self, ids)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        Self::do_have(self, id)
    }

    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        Self::do_clear(self, namespace)
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        Self::do_delete(self, ids)
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        Ok(Self::do_save(self, values, lifetime)?.is_empty())
    }

    fn close_on_shutdown(&self) {
        self.redis.close_on_shutdown();
    }

    fn duplicate(&self) -> Self {
        Self {
            redis: self.redis.clone(),
            marshaller: Arc::clone(&self.marshaller),
        }
    }
}
