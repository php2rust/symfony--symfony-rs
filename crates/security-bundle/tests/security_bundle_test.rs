//! Port of `Tests/SecurityBundleTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/SecurityBundleTest.php

use php2rs_rustfony_security_bundle::SecurityBundle;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::kernel::BundleInterface as _;

#[test]
fn testTheDataCollectorListenerRemovalPassIsRegistered() {
    let bundle = SecurityBundle::new();
    let mut container = ContainerBuilder::new();
    container.register_extension(bundle.get_container_extension().unwrap().unwrap());
    bundle.build(&mut container).unwrap();

    let config = container.get_compiler_pass_config();
    let passes = [
        config.get_before_optimization_passes(),
        config.get_optimization_passes(),
        config.get_before_removing_passes(),
        config.get_removing_passes(),
        config.get_after_removing_passes(),
    ]
    .concat();

    assert!(passes.iter().any(|pass| pass.class()
        == "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\RemoveSecurityDataCollectorListenerPass"));
}
