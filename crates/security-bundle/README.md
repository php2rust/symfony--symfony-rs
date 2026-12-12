# Symfony Security Bundle

Private workspace crate: a port of parts of `symfony/security-bundle`
(upstream commit of the pinned `upstream/symfony/security-bundle`). MIT;
Symfony source and tests copyright Fabien Potencier. No PHP source code is
used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::Processor;
use symfony_security_bundle::dependency_injection::MainConfiguration;
use symfony_security_bundle::dependency_injection::security::user_provider::InMemoryFactory;

# fn main() -> Result<(), Box<dyn std::error::Error>> {
# symfony_config::composer::set_installed_versions([("symfony/security-bundle", Some("8.1.9.0"))]);
let configuration = MainConfiguration::new(vec![], vec![Arc::new(InMemoryFactory::new())]);
let config = php_array![
    "providers" => php_array![
        "users" => php_array![
            "memory" => php_array![
                "users" => php_array!["kevin" => php_array!["password" => "pass", "roles" => "ROLE_USER"]],
            ],
        ],
    ],
    "firewalls" => php_array!["main" => php_array!["lazy" => true]],
];
let processed = Processor::new()
    .process_configuration(&configuration, &PhpArray::list([Value::Array(config)]))?;
let main = processed.get(&Key::from("firewalls")).and_then(Value::as_array)
    .and_then(|f| f.get(&Key::from("main"))).and_then(Value::as_array).cloned().unwrap_or_default();
assert_eq!(main.get(&Key::from("user_checker")), Some(&Value::from("security.user_checker")));
# Ok(())
# }
```

| Contract | Source | Evidence |
|---|---|---|
| The `security` configuration tree: access denied URL, session fixation strategy, `expose_security_errors` (strings become `ExposeSecurityLevel` cases), deprecated `erase_credentials`, access decision manager, password hashers, user providers (`id`, `chain` and the factories' keys), firewalls (logout with CSRF defaults, cookies and `Clear-Site-Data` directives, switch user, required badges, the factories' keys, unreachable `check_path`s), access control, role hierarchy | `DependencyInjection/MainConfiguration.php` | MainConfigurationTest (14) |
| `AuthenticatorFactoryInterface` (with `AbstractFactory`, `StatelessAuthenticatorFactoryInterface`, `FirewallListenerFactoryInterface` and `PrependExtensionInterface` as methods with defaults), `UserProviderFactoryInterface`, `InMemoryFactory` (the `memory` provider: its configuration and the `security.user.provider.in_memory` child definition with the users) | `DependencyInjection/Security/Factory/AuthenticatorFactoryInterface.php`, `DependencyInjection/Security/UserProvider/*.php` | MainConfigurationTest, `in_memory_factory_test.rs` |

Differences from PHP:

- `required_badges` knows the badge classes of symfony/security-http only:
  PHP's `class_exists()` also accepts any other loaded class.

Not ported (their tests stay `pending`): `SecurityExtension`,
`SecurityBundle`, the service files, the compiler passes, the
authenticator factories, the LDAP user provider, the firewall map and
contexts, the commands, the data collector and the rest of the bundle.
