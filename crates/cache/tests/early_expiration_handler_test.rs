//! EarlyExpirationHandlerTest.php at symfony/cache (`time-sensitive`: the
//! clock is mocked, so `usleep(30000)` moves it 30 ms). The anonymous
//! computation service is a `CallbackObject`.
//!
//! Upstream: symfony/cache Tests/Messenger/EarlyExpirationHandlerTest.php

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};
use symfony_cache::filesystem_adapter::FilesystemAdapterObject;
use symfony_cache::messenger::{CallbackObject, EarlyExpirationHandler, EarlyExpirationMessage};
use symfony_cache::{CacheItem, FilesystemAdapter};
use symfony_cache_contracts::{CacheInterface, METADATA_CTIME, METADATA_EXPIRY};
use symfony_dependency_injection::{Container, ReverseContainer, ServiceLocator};

#[test]
fn testHandle() {
    let _clock = php_value::clock::mock(1_700_000_000);
    let dir = std::env::temp_dir().join(format!("symfony-cache-handler-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let pool = Arc::new(
        FilesystemAdapter::create(b"", 0, Some(dir.to_string_lossy().as_bytes()), None).unwrap(),
    );
    let pool_value = Value::new_object(FilesystemAdapterObject(pool.clone()));
    let mut item = pool.get_item(b"foo").unwrap();
    item.set(Value::Int(234));

    let computation_service = Value::new_object(CallbackObject::new(
        "CallbackInterface@anonymous",
        Arc::new(|item: &mut CacheItem, _: &mut bool| {
            php_value::clock::usleep(30000);
            item.expires_after(Some(Ttl::Seconds(3600)));
            Ok(Value::Int(123))
        }),
    ));

    let container = Container::new(None);
    container
        .set("computation_service", Some(computation_service.clone()))
        .unwrap();
    container
        .set("cache_pool", Some(pool_value.clone()))
        .unwrap();
    let reverse_container =
        ReverseContainer::new(container, Arc::new(ServiceLocator::new(Vec::new())), None);

    let msg = EarlyExpirationMessage::create(
        &reverse_container,
        &computation_service,
        &item,
        &pool_value,
    )
    .unwrap();

    let handler = EarlyExpirationHandler::new(reverse_container);

    handler.invoke(&msg).unwrap();

    let mut metadata = PhpArray::new();
    let value = pool
        .get(
            b"foo",
            &mut |_, _| panic!("the item must be a hit"),
            Some(0.0),
            &mut metadata,
        )
        .unwrap();
    assert!(value.identical(&Value::Int(123)));

    let ctime = php_value::ops::to_int(metadata.get(&Key::from(METADATA_CTIME)).unwrap());
    assert!(ctime > 25, "{ctime}");
    let expiry = php_value::ops::to_float(metadata.get(&Key::from(METADATA_EXPIRY)).unwrap());
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP compares the int time() with a float"
    )]
    let now = php_value::clock::time() as f64;
    assert!(expiry > now, "{expiry}");
    let _ = std::fs::remove_dir_all(&dir);
}
