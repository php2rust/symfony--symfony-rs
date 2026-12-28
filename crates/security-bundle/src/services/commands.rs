//! The constructors of the commands of `console.php`,
//! `debug_console.php` and `security_role_hierarchy_dump_command.php`
//! (feature `console`): `debug:firewall`, `debug:roles`,
//! `debug:security:role-hierarchy` and `security:hash-password`.
//!
//! `security:oidc:generate-token` has none: its `addGenerator()` calls
//! need a command that is not made yet.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::SharedCommand;
use symfony_console::command::command::Command;
use symfony_console::exception::ConsoleError;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Result, from_thrown};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_kernel::services::{arc_of, argument};
use symfony_password_hasher::PasswordHasherFactoryInterface;
use symfony_password_hasher::command::UserPasswordHashCommand;

use super::authenticators::authenticator_of;
use super::expression::{ROLE_HIERARCHY_INTERFACE, debug_role_hierarchy_of, role_hierarchy_of};
use super::object::ServiceObject;
use super::{Iterable, add, required, type_error};
use crate::command::debug_roles_command::{DEBUG_ROLES_COMMAND, DebugRolesCommand, DebuggedRoles};
use crate::command::{DebugFirewallCommand, SecurityRoleHierarchyDumpCommand};

const DEBUG_FIREWALL_COMMAND: &str =
    "Symfony\\Bundle\\SecurityBundle\\Command\\DebugFirewallCommand";
const ROLE_HIERARCHY_DUMP_COMMAND: &str =
    "Symfony\\Bundle\\SecurityBundle\\Command\\SecurityRoleHierarchyDumpCommand";
const USER_PASSWORD_HASH_COMMAND: &str =
    "Symfony\\Component\\PasswordHasher\\Command\\UserPasswordHashCommand";
const CONTAINER_INTERFACE: &str = "Psr\\Container\\ContainerInterface";

/// A made command as a service.
fn shared(command: std::result::Result<Command, ConsoleError>) -> Result<Value> {
    command
        .map(|command| SharedCommand::new(command).to_value())
        .map_err(|error| from_thrown(error.class(), error.message()))
}

/// The strings of an array argument.
fn strings(arguments: &PhpArray, position: i64, name: &str) -> Vec<String> {
    argument(arguments, position, name)
        .as_array()
        .map_or_else(Vec::new, |array| {
            array
                .values()
                .filter_map(Value::to_php_string)
                .map(|value| value.to_string_lossy().into_owned())
                .collect()
        })
}

/// Declares to `registry` the constructors of the commands.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    // `new DebugFirewallCommand($firewallNames, $contexts,
    // $eventDispatchers, $authenticators)`.
    add(registry, DEBUG_FIREWALL_COMMAND, |arguments| {
        let class = DEBUG_FIREWALL_COMMAND;
        let locator = |position, name| {
            required(
                arguments,
                class,
                position,
                name,
                CONTAINER_INTERFACE,
                arc_of::<ServiceLocator>,
            )
        };
        let given = argument(arguments, 3, "authenticators");
        let mut authenticators = Vec::new();
        for (firewall, values) in given.as_array().cloned().unwrap_or_default().iter() {
            let mut of_firewall = Vec::new();
            if let Some(values) = Iterable::of(values) {
                for value in values.values()? {
                    of_firewall.push(authenticator_of(&value).ok_or_else(|| {
                        type_error(
                            class,
                            3,
                            "authenticators",
                            "Symfony\\Component\\Security\\Http\\Authenticator\\AuthenticatorInterface[][]",
                            &value,
                        )
                    })?);
                }
            }
            authenticators.push((
                String::from_utf8_lossy(&firewall.bytes()).into_owned(),
                of_firewall,
            ));
        }
        shared(
            DebugFirewallCommand::new(
                strings(arguments, 0, "firewallNames"),
                locator(1, "contexts")?,
                locator(2, "eventDispatchers")?,
                authenticators,
            )
            .command(),
        )
    });
    // `new DebugRolesCommand($roleHierarchy)`.
    add(registry, DEBUG_ROLES_COMMAND, |arguments| {
        let value = argument(arguments, 0, "roleHierarchy");
        let hierarchy = match debug_role_hierarchy_of(&value) {
            Some(hierarchy) => DebuggedRoles::BuiltIn(hierarchy),
            None => DebuggedRoles::Custom(role_hierarchy_of(&value).ok_or_else(|| {
                type_error(
                    DEBUG_ROLES_COMMAND,
                    0,
                    "roleHierarchy",
                    ROLE_HIERARCHY_INTERFACE,
                    &value,
                )
            })?),
        };
        shared(DebugRolesCommand::new(hierarchy).command())
    });
    // `new SecurityRoleHierarchyDumpCommand($roleHierarchy)`.
    add(registry, ROLE_HIERARCHY_DUMP_COMMAND, |arguments| {
        let hierarchy = required(
            arguments,
            ROLE_HIERARCHY_DUMP_COMMAND,
            0,
            "roleHierarchy",
            ROLE_HIERARCHY_INTERFACE,
            role_hierarchy_of,
        )?;
        shared(SecurityRoleHierarchyDumpCommand::new(hierarchy).command())
    });
    // `new UserPasswordHashCommand($hasherFactory, $userClasses)`.
    add(registry, USER_PASSWORD_HASH_COMMAND, |arguments| {
        let factory = required(
            arguments,
            USER_PASSWORD_HASH_COMMAND,
            0,
            "hasherFactory",
            "Symfony\\Component\\PasswordHasher\\Hasher\\PasswordHasherFactoryInterface",
            ServiceObject::<dyn PasswordHasherFactoryInterface>::of,
        )?;
        shared(
            UserPasswordHashCommand::new(factory, strings(arguments, 1, "userClasses")).command(),
        )
    });
}
