//! Port of Symfony\Component\Cache\Tests\DependencyInjection\CachePoolClearerPassTest.php.
//!
//! Upstream: symfony/cache Tests/DependencyInjection/CachePoolClearerPassTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_cache::dependency_injection::{CachePoolClearerPass, CachePoolPass};
use symfony_dependency_injection::compiler::{CompilerPassInterface, RemoveUnusedDefinitionsPass};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const PSR6_CACHE_CLEARER: &str = "Symfony\\Component\\HttpKernel\\CacheClearer\\Psr6CacheClearer";

#[test]
fn testPoolRefsAreWeak() {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.container_class", Value::from("app"))
        .unwrap();
    container
        .set_parameter("kernel.project_dir", Value::from("foo"))
        .unwrap();

    let global_clearer = Definition::new(Some(PSR6_CACHE_CLEARER), PhpArray::new());
    global_clearer.set_public(true);
    container
        .set_definition("cache.global_clearer", global_clearer.clone())
        .unwrap();

    let public_pool = Definition::new(None, PhpArray::new());
    public_pool.set_public(true);
    public_pool.add_argument(Value::from("namespace"));
    public_pool.add_tag("cache.pool", php_array!["clearer" => "clearer_alias"]);
    container
        .set_definition("public.pool", public_pool)
        .unwrap();

    let public_pool = Definition::new(None, PhpArray::new());
    public_pool.set_public(true);
    public_pool.add_argument(Value::from("namespace"));
    public_pool.add_tag(
        "cache.pool",
        php_array!["clearer" => "clearer_alias", "name" => "pool2"],
    );
    container
        .set_definition("public.pool2", public_pool)
        .unwrap();

    let private_pool = Definition::new(None, PhpArray::new());
    private_pool.add_argument(Value::from("namespace"));
    private_pool.add_tag("cache.pool", php_array!["clearer" => "clearer_alias"]);
    container
        .set_definition("private.pool", private_pool)
        .unwrap();

    let clearer = Definition::new(None, PhpArray::new());
    clearer.set_public(true);
    container
        .set_definition("clearer", clearer.clone())
        .unwrap();
    container.set_alias("clearer_alias", "clearer").unwrap();

    CachePoolPass::new().process(&mut container).unwrap();
    RemoveUnusedDefinitionsPass::new()
        .process(&mut container)
        .unwrap();
    CachePoolClearerPass::new().process(&mut container).unwrap();

    let mut pools = PhpArray::new();
    pools.insert("public.pool", Value::from(Reference::new("public.pool")));
    pools.insert("pool2", Value::from(Reference::new("public.pool2")));
    let expected = Value::Array(PhpArray::list([Value::Array(pools)]));
    assert!(phpunit_equals(
        &expected,
        &Value::Array(clearer.arguments())
    ));
    assert!(phpunit_equals(
        &expected,
        &Value::Array(global_clearer.arguments())
    ));
}
