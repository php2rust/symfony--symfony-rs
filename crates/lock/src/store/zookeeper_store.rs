//! `ZookeeperStore`: locks as ephemeral `ZooKeeper` nodes (feature
//! `zookeeper`), over this crate's `\Zookeeper` client
//! ([`crate::zookeeper::Zookeeper`]).
//!
//! Upstream gives the `ZookeeperException` to the constructor of the lock
//! exception as its message, so PHP's message is the string form of the
//! exception, with its file, line and stack trace. Here the message is
//! the first part of that string: `<class>: <message>`.
//!
//! Upstream: symfony/lock Store/ZookeeperStore.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::exception::{Exception, ExceptionClass, Result};
use crate::key::Key;
use crate::persisting_store_interface::PersistingStoreInterface;
use crate::php;
use crate::store::expiring_store_trait::check_not_expired;
use crate::zookeeper::{self, Acl, Zookeeper, ZookeeperException};

/// `ZookeeperStore::class`, also the key state that holds the token.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\ZookeeperStore";

/// `ZookeeperStore`.
#[derive(Debug)]
pub struct ZookeeperStore {
    zookeeper: Arc<Zookeeper>,
}

/// `new $class($exception)`: the message is the exception as a string.
fn wrap(class: ExceptionClass, exception: &ZookeeperException) -> Exception {
    Exception::new(
        class,
        format!("{}: {}", exception.class(), exception.message()),
    )
}

impl ZookeeperStore {
    /// `new ZookeeperStore($zookeeper)`.
    pub const fn new(zookeeper: Arc<Zookeeper>) -> Self {
        Self { zookeeper }
    }

    /// `ZookeeperStore::createConnection($dsn)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a DSN that is not `zookeeper:` or
    /// that `parse_url()` rejects.
    pub fn create_connection(dsn: &str) -> Result<Zookeeper> {
        if !dsn.starts_with("zookeeper:") {
            return Err(Exception::invalid_argument(
                "Unsupported DSN for Zookeeper.",
            ));
        }

        let Some(params) = php2rs_compatibility_tools::value::url::parse_url(dsn.as_bytes()) else {
            return Err(Exception::invalid_argument("Invalid Zookeeper DSN."));
        };

        let host = String::from_utf8_lossy(params.host.as_deref().unwrap_or_default()).into_owned();
        // `/:\d++$/D`
        let has_port = |host: &str| {
            host.rsplit_once(':').is_some_and(|(_, port)| {
                !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit())
            })
        };
        let port = params.port.map_or(2181, i64::from);
        let hosts: Vec<String> = host
            .split(',')
            .map(|host| {
                if has_port(host) {
                    host.to_owned()
                } else {
                    format!("{host}:{port}")
                }
            })
            .collect();

        Ok(Zookeeper::new(&hosts.join(",")))
    }

    /// `createNewLock($node, $value)`: an ephemeral node, open to all.
    fn create_new_lock(&self, node: &str, value: &str) -> Result<()> {
        // Default Node Permissions
        let acl = [Acl {
            perms: zookeeper::PERM_ALL,
            scheme: "world".to_owned(),
            id: "anyone".to_owned(),
        }];
        // This ensures that the nodes are deleted when the client session to zookeeper server ends.
        let flags = zookeeper::EPHEMERAL;

        match self.zookeeper.create(node, value.as_bytes(), &acl, flags) {
            Ok(_) => Ok(()),
            Err(ex) if ex.code == zookeeper::NODEEXISTS => {
                Err(wrap(ExceptionClass::LockConflicted, &ex))
            }
            Err(ex) => Err(wrap(ExceptionClass::LockAcquiring, &ex)),
        }
    }

    /// `getKeyResource($key)`: a node at the root.
    fn key_resource(key: &Key) -> String {
        // Since we do not support storing locks as multi-level nodes, we convert them to be stored at root level.
        // For example: foo/bar will become /foo-bar and /foo/bar will become /-foo-bar
        let mut resource = key.to_string();

        if resource.contains('/') {
            let hash = php::sha1_hex(resource.as_bytes());
            resource = format!("{}-{hash}", resource.replace('/', "-"));
        }

        if resource.is_empty() {
            resource = php::sha1_hex(b"");
        }

        format!("/{resource}")
    }

    /// `getUniqueToken($key)`.
    fn unique_token(key: &Key) -> String {
        if !key.has_state(CLASS) {
            let token = php::base64_encode(&php::random_bytes(32));
            key.set_state(CLASS, Value::from(token));
        }
        match key.get_state(CLASS) {
            Some(Value::String(token)) => token.to_string_lossy().into_owned(),
            _ => String::new(),
        }
    }
}

impl PersistingStoreInterface for ZookeeperStore {
    fn save(&self, key: &Key) -> Result<()> {
        if self.exists(key)? {
            return Ok(());
        }

        let resource = Self::key_resource(key);
        let token = Self::unique_token(key);

        self.create_new_lock(&resource, &token)?;
        key.mark_unserializable();

        check_not_expired(self, key)
    }

    fn delete(&self, key: &Key) -> Result<()> {
        if !self.exists(key)? {
            return Ok(());
        }
        let resource = Self::key_resource(key);
        // For Zookeeper Ephemeral Nodes, the node will be deleted upon session death. But, if we want to unlock
        // the lock before proceeding further in the session, the client should be aware of this
        self.zookeeper
            .delete(&resource)
            .map_err(|ex| wrap(ExceptionClass::LockReleasing, &ex))
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        if !key.has_state(CLASS) {
            return Ok(false);
        }

        let resource = Self::key_resource(key);
        Ok(match self.zookeeper.get(&resource) {
            Ok(value) => value.as_deref() == Some(Self::unique_token(key).as_bytes()),
            Err(_) => false,
        })
    }

    fn put_off_expiration(&self, key: &Key, _ttl: f64) -> Result<()> {
        if !self.exists(key)? {
            return Err(Exception::conflicted());
        }
        Ok(())
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}
