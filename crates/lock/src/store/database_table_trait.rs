//! `DatabaseTableTrait`: the table options, the key names and tokens, and
//! the random pruning of the PDO and Doctrine DBAL stores.
//!
//! Upstream: symfony/lock Store/DatabaseTableTrait.php

use php2rs_compatibility_tools::value::Value;

use crate::exception::{Exception, ExceptionClass, Result};
use crate::key::Key;
use crate::php;

/// `__METHOD__` in the trait names the trait.
const TRAIT: &str = "Symfony\\Component\\Lock\\Store\\DatabaseTableTrait";

/// The `db_table`, `db_id_col`, `db_token_col` and `db_expiration_col`
/// options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableOptions {
    /// `db_table` (`lock_keys`).
    pub table: String,
    /// `db_id_col` (`key_id`).
    pub id_col: String,
    /// `db_token_col` (`key_token`).
    pub token_col: String,
    /// `db_expiration_col` (`key_expiration`).
    pub expiration_col: String,
}

impl Default for TableOptions {
    fn default() -> Self {
        Self {
            table: "lock_keys".to_owned(),
            id_col: "key_id".to_owned(),
            token_col: "key_token".to_owned(),
            expiration_col: "key_expiration".to_owned(),
        }
    }
}

/// The state `init()` sets up.
#[derive(Debug, Clone)]
pub struct DatabaseTable {
    /// The table and its columns.
    pub options: TableOptions,
    /// `$gcProbability`.
    pub gc_probability: f64,
    /// `$initialTtl`, in seconds.
    pub initial_ttl: i64,
    /// `__CLASS__`: the store class, the key state of the token.
    class: &'static str,
}

impl DatabaseTable {
    /// `init($options, $gcProbability, $initialTtl)` of the store `class`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a probability outside [0, 1],
    /// `InvalidTtlException` for a TTL under 1.
    pub fn init(
        class: &'static str,
        options: TableOptions,
        gc_probability: f64,
        initial_ttl: i64,
    ) -> Result<Self> {
        if !(0.0..=1.0).contains(&gc_probability) {
            return Err(Exception::invalid_argument(format!(
                "\"{TRAIT}::init\" requires gcProbability between 0 and 1, \"{gc_probability:.6}\" given."
            )));
        }
        if initial_ttl < 1 {
            return Err(Exception::new(
                ExceptionClass::InvalidTtl,
                format!(
                    "\"{TRAIT}::init()\" expects a strictly positive TTL, \"{initial_ttl}\" given."
                ),
            ));
        }
        Ok(Self {
            options,
            gc_probability,
            initial_ttl,
            class,
        })
    }

    /// `getKeyName($key)`. Names of up to 63 lowercase ASCII letters,
    /// digits and `._:-` are kept as is. Other names are hashed with
    /// SHA-256, because the database could reject these names, truncate
    /// them at a null byte or ignore case and accents. A hash has 64
    /// characters, so it can't be equal to a name kept as is.
    pub fn key_name(key: &Key) -> String {
        let resource = key.resource();
        let kept = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b':' | b'-');
        if resource.len() < 64 && resource.bytes().all(kept) {
            return resource.to_owned();
        }
        php::sha256_hex(resource.as_bytes())
    }

    /// `getUniqueToken($key)`: the key's token, made on first use.
    pub fn unique_token(&self, key: &Key) -> String {
        if !key.has_state(self.class) {
            let token = php::base64_encode(&php::random_bytes(32));
            key.set_state(self.class, Value::from(token));
        }
        key.get_state(self.class)
            .and_then(|v| v.to_php_string())
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
    }

    /// Whether `randomlyPrune()` prunes this time.
    pub fn should_prune(&self) -> bool {
        self.gc_probability > 0.0
            && (self.gc_probability >= 1.0
                || {
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "random_int(0, PHP_INT_MAX) / PHP_INT_MAX is a float division in PHP too"
                    )]
                    let draw = php::random_int(0, i64::MAX) as f64 / i64::MAX as f64;
                    draw <= self.gc_probability
                })
    }
}
