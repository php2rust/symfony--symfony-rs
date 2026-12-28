//! Tests/Loader/Configurator/EnvConfiguratorTest.php at
//! symfony/dependency-injection 7e8d8611; the data provider's rows run in
//! a loop. `myProcessor()` (a `__call()`) is [`EnvConfigurator::call`].
//!
//! Upstream: symfony/dependency-injection Tests/Loader/Configurator/EnvConfiguratorTest.php

use php2rs_rustfony_dependency_injection::loader::configurator::EnvConfigurator;

const STRING_BACKED_ENUM: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\StringBackedEnum";

#[test]
fn test() {
    for (expected, env_configurator) in [
        ("%env(FOO)%".to_string(), EnvConfigurator::new("FOO")),
        (
            "%env(string:FOO)%".to_string(),
            EnvConfigurator::new("string:FOO"),
        ),
        (
            "%env(string:FOO)%".to_string(),
            EnvConfigurator::new("FOO").string(),
        ),
        (
            "%env(key:path:url:FOO)%".to_string(),
            EnvConfigurator::new("FOO").url().key("path"),
        ),
        (
            "%env(default:fallback:bar:arg1:FOO)%".to_string(),
            EnvConfigurator::new("FOO")
                .custom("bar", &["arg1"])
                .default("fallback"),
        ),
        (
            "%env(my_processor:my_argument:FOO)%".to_string(),
            EnvConfigurator::new("FOO").call("myProcessor", &["my_argument"]),
        ),
        (
            format!("%env(enum:{STRING_BACKED_ENUM}:FOO)%"),
            EnvConfigurator::new("FOO").r#enum(STRING_BACKED_ENUM),
        ),
    ] {
        assert_eq!(expected, env_configurator.to_string());
    }
}
