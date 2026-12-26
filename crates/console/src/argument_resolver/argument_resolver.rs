//! Port of Symfony\Component\Console\ArgumentResolver\ArgumentResolver.php,
//! with ArgumentResolverInterface.php and the exceptions: the values of
//! the parameters of a command's callable, from its value resolvers.
//!
//! The callable is declared ([`Function`]) instead of reflected. The named
//! resolvers (`$namedResolvers`, a service locator upstream) are a
//! [`NamedResolvers`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ArgumentResolver.php ArgumentResolver/ArgumentResolverInterface.php ArgumentResolver/Exception/NearMissValueResolverException.php ArgumentResolver/Exception/ResolverNotFoundException.php

use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::Type;

use super::value_resolver::backed_enum_value_resolver::BackedEnumValueResolver;
use super::value_resolver::builtin_type_value_resolver::BuiltinTypeValueResolver;
use super::value_resolver::date_time_value_resolver::DateTimeValueResolver;
use super::value_resolver::default_value_resolver::DefaultValueResolver;
use super::value_resolver::input_file_value_resolver::InputFileValueResolver;
use super::value_resolver::map_input_value_resolver::MapInputValueResolver;
use super::value_resolver::value_resolver_interface::ValueResolverInterface;
use super::value_resolver::variadic_value_resolver::VariadicValueResolver;
use crate::attribute::argument::Argument;
use crate::attribute::option::Option as OptionAttribute;
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::command::invokable_command::{CORE_UTILITY_TYPES, Function};
use crate::exception::{ConsoleError, Result};
use crate::input::input::Input;

/// `NearMissValueResolverException::class`.
pub const NEAR_MISS_CLASS: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\Exception\\NearMissValueResolverException";

/// `ResolverNotFoundException::class`.
pub const RESOLVER_NOT_FOUND_CLASS: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\Exception\\ResolverNotFoundException";

/// `new NearMissValueResolverException($message)`.
pub fn near_miss(message: impl Into<String>) -> ConsoleError {
    ConsoleError::Other {
        class: NEAR_MISS_CLASS.to_owned(),
        message: message.into(),
    }
}

/// `new ResolverNotFoundException($name, $alternatives)`.
pub fn resolver_not_found(name: &str, alternatives: &[String]) -> ConsoleError {
    let mut message = format!("You have requested a non-existent resolver \"{name}\".");
    if !alternatives.is_empty() {
        if alternatives.len() == 1 {
            message.push_str(" Did you mean this: \"");
        } else {
            message.push_str(" Did you mean one of these: \"");
        }
        message.push_str(&alternatives.join("\", \""));
        message.push_str("\"?");
    }
    ConsoleError::Other {
        class: RESOLVER_NOT_FOUND_CLASS.to_owned(),
        message,
    }
}

/// `ArgumentResolverInterface`.
pub trait ArgumentResolverInterface: Send + Sync {
    /// `getArguments($input, $command, $reflector)`: the arguments to pass
    /// to the command's callable after resolution.
    fn get_arguments(&self, input: &Input, command: &Function) -> Result<Vec<Value>>;
}

/// The resolvers an argument can pin by name (`$namedResolvers`, a
/// service locator).
pub trait NamedResolvers: Send + Sync {
    /// `has($name)`.
    fn has(&self, name: &str) -> bool;

    /// `get($name)`.
    fn get(&self, name: &str) -> Result<Arc<dyn ValueResolverInterface>>;

    /// `array_keys($namedResolvers->getProvidedServices())`, when it is a
    /// `ServiceProviderInterface`.
    fn provided(&self) -> Vec<String>;
}

/// One of the resolvers: its key (a name, or none for an int key) and the
/// resolver.
pub type KeyedResolver = (Option<String>, Arc<dyn ValueResolverInterface>);

/// symfony/uid's `UidValueResolver`, once registered.
static UID_VALUE_RESOLVER: OnceLock<Arc<dyn ValueResolverInterface>> = OnceLock::new();

/// Makes `resolver` the `new UidValueResolver()` of this crate: the
/// default resolvers and `#[MapInput]` use it. symfony-uid's
/// `UidValueResolver::register()` calls it; only the first call counts.
pub fn register_uid_value_resolver(resolver: Arc<dyn ValueResolverInterface>) {
    UID_VALUE_RESOLVER.get_or_init(|| resolver);
}

/// `new UidValueResolver()`, when symfony/uid's is registered.
pub(crate) fn uid_value_resolver() -> Option<Arc<dyn ValueResolverInterface>> {
    UID_VALUE_RESOLVER.get().cloned()
}

/// `ArgumentResolver`.
#[derive(Clone, Default)]
pub struct ArgumentResolver {
    argument_value_resolvers: Vec<KeyedResolver>,
    named_resolvers: Option<Arc<dyn NamedResolvers>>,
}

impl std::fmt::Debug for ArgumentResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArgumentResolver")
            .field(
                "resolvers",
                &self
                    .argument_value_resolvers
                    .iter()
                    .map(|(_, r)| r.class().to_owned())
                    .collect::<Vec<_>>(),
            )
            .field("named_resolvers", &self.named_resolvers.is_some())
            .finish()
    }
}

/// PHP's `\LogicException`, `\RuntimeException` or
/// `\InvalidArgumentException`.
fn spl(class: &str, message: String) -> ConsoleError {
    ConsoleError::Other {
        class: class.to_owned(),
        message,
    }
}

impl ArgumentResolver {
    /// `ArgumentResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\ArgumentResolver\\ArgumentResolver";

    /// `new ArgumentResolver($argumentValueResolvers, $namedResolvers)`.
    pub fn new(
        argument_value_resolvers: Vec<KeyedResolver>,
        named_resolvers: Option<Arc<dyn NamedResolvers>>,
    ) -> Self {
        Self {
            argument_value_resolvers,
            named_resolvers,
        }
    }

    /// `new ArgumentResolver($argumentValueResolvers)` of resolvers with
    /// int keys.
    pub fn with_resolvers(resolvers: Vec<Arc<dyn ValueResolverInterface>>) -> Self {
        Self::new(resolvers.into_iter().map(|r| (None, r)).collect(), None)
    }

    /// `ArgumentResolver::getDefaultArgumentValueResolvers()`.
    ///
    /// The `UidValueResolver` is among them once symfony-uid's
    /// `UidValueResolver::register()` ran (symfony/uid depends on this
    /// crate, not the other way round).
    pub fn get_default_argument_value_resolvers() -> Vec<Arc<dyn ValueResolverInterface>> {
        let builtin_type_resolver: Arc<dyn ValueResolverInterface> =
            Arc::new(BuiltinTypeValueResolver);
        let backed_enum_resolver: Arc<dyn ValueResolverInterface> =
            Arc::new(BackedEnumValueResolver);
        let date_time_resolver: Arc<dyn ValueResolverInterface> =
            Arc::new(DateTimeValueResolver::default());
        let input_file_resolver: Arc<dyn ValueResolverInterface> = Arc::new(InputFileValueResolver);
        let uid_resolver = uid_value_resolver();
        let mut resolvers = vec![Arc::clone(&backed_enum_resolver)];
        resolvers.extend(uid_resolver.clone());
        resolvers.extend([
            Arc::clone(&input_file_resolver),
            Arc::clone(&builtin_type_resolver),
            Arc::new(
                MapInputValueResolver::new(
                    builtin_type_resolver,
                    backed_enum_resolver,
                    Arc::clone(&date_time_resolver),
                    None,
                )
                .with_input_file_resolver(Some(input_file_resolver))
                .with_uid_resolver(uid_resolver),
            ),
            date_time_resolver,
            Arc::new(DefaultValueResolver),
            Arc::new(VariadicValueResolver),
        ]);
        resolvers
    }
}

impl ArgumentResolverInterface for ArgumentResolver {
    #[expect(clippy::too_many_lines, reason = "upstream's method")]
    fn get_arguments(&self, input: &Input, command: &Function) -> Result<Vec<Value>> {
        let mut arguments = Vec::new();

        for parameter in &command.parameters {
            let member = ReflectionMember::new(parameter, &command.source);
            let argument_name = member.get_name();
            let type_name = member.get_type_name();

            // core utilities are injected by InvokableCommand, so they must not yield an argument here
            if type_name.is_some_and(|t| CORE_UTILITY_TYPES.contains(&t)) {
                continue;
            }

            let mut argument_value_resolvers = self.argument_value_resolvers.clone();
            let mut disabled_resolvers: HashSet<String> = HashSet::new();

            let attributes = member.value_resolver_attributes();
            if let Some(named_resolvers) = &self.named_resolvers
                && !attributes.is_empty()
            {
                let mut resolver_name: Option<String> = None;
                for attribute in attributes {
                    if attribute.disabled {
                        disabled_resolvers.insert(attribute.resolver);
                    } else if resolver_name.is_some() {
                        return Err(spl(
                            "LogicException",
                            format!(
                                "You can only pin one resolver per argument, but argument \"${}\" of \"{}\" has more.",
                                member.get_name(),
                                member.get_source_name()
                            ),
                        ));
                    } else {
                        resolver_name = Some(attribute.resolver);
                    }
                }

                if let Some(resolver_name) = resolver_name {
                    if !named_resolvers.has(&resolver_name) {
                        return Err(resolver_not_found(
                            &resolver_name,
                            &named_resolvers.provided(),
                        ));
                    }

                    argument_value_resolvers = vec![(None, named_resolvers.get(&resolver_name)?)];
                }
            }

            let mut value_resolver_exceptions: Vec<String> = Vec::new();
            let mut resolved = false;
            for (name, resolver) in &argument_value_resolvers {
                let key = name
                    .as_deref()
                    .unwrap_or_else(|| resolver.decorated_class());
                if disabled_resolvers.contains(key) {
                    continue;
                }

                let values = match resolver.resolve(argument_name, input, &member) {
                    Ok(values) => values,
                    Err(e) if e.class() == NEAR_MISS_CLASS => {
                        value_resolver_exceptions.push(e.message().to_owned());
                        Vec::new()
                    }
                    Err(e) => return Err(e),
                };
                let count = values.len();
                arguments.extend(values);

                if 1 < count && !member.is_variadic() {
                    return Err(spl(
                        "InvalidArgumentException",
                        format!(
                            "\"{}::resolve()\" must yield at most one value for non-variadic arguments.",
                            resolver.class()
                        ),
                    ));
                }

                if count > 0 {
                    resolved = true;
                    break;
                }
            }
            if resolved {
                continue;
            }

            // For variadic parameters with explicit input mapping, 0 values is valid
            if member.is_variadic()
                && (Argument::try_from(&member)?.is_some()
                    || OptionAttribute::try_from(&member)?.is_some())
            {
                continue;
            }

            let mut reasons = value_resolver_exceptions;
            if reasons.is_empty() {
                reasons.push(format!(
                    "The parameter has no #[Argument], #[Option], or #[MapInput] attribute, and its type \"{}\" cannot be auto-resolved.",
                    match type_name {
                        Some(name) => name.to_owned(),
                        None => format_type(member.get_type()),
                    }
                ));
                reasons.push("Add an attribute to map this parameter to command input.".to_owned());
            }

            return Err(spl(
                "RuntimeException",
                format!(
                    "Could not resolve parameter \"${}\" of command \"{}\".\n\nPossible reasons:\n  • {}",
                    member.get_name(),
                    member.get_source_name(),
                    reasons.join("\n  • ")
                ),
            ));
        }

        Ok(arguments)
    }
}

/// `formatType($type)`.
fn format_type(ty: Option<&Type>) -> String {
    match ty {
        None => "unknown".to_owned(),
        Some(Type::Named(name)) => name.clone(),
        Some(Type::Union(types)) => join_types(types, "|"),
        Some(Type::Intersection(types)) => join_types(types, "&"),
    }
}

fn join_types(types: &[Type], separator: &str) -> String {
    let types: Vec<String> = types
        .iter()
        .map(|ty| match ty {
            Type::Intersection(_) => format!("({})", format_type(Some(ty))),
            ty => format_type(Some(ty)),
        })
        .collect();
    types.join(separator)
}
