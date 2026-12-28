//! Port of Symfony\Component\HttpKernel\DependencyInjection\RegisterCompiledExpressionLanguagesPass.php:
//! decorates the expression languages tagged
//! `expression_language.compiled` with a `CompiledExpressionLanguage`, and
//! tells the collector of their expressions which ones they evaluate.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DependencyInjection/RegisterCompiledExpressionLanguagesPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, InvalidBehavior, Reference, Result};

const COLLECTOR: &str = "expression_language.collector";
const CACHE_WARMER: &str = "expression_language.cache_warmer";
const LINT_COMMAND: &str = "console.command.expression_lint";
const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";
const COMPILED_EXPRESSION_LANGUAGE: &str =
    "Symfony\\Component\\ExpressionLanguage\\CompiledExpressionLanguage";

/// `class RegisterCompiledExpressionLanguagesPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegisterCompiledExpressionLanguagesPass;

impl RegisterCompiledExpressionLanguagesPass {
    /// `RegisterCompiledExpressionLanguagesPass::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\DependencyInjection\\RegisterCompiledExpressionLanguagesPass";

    /// `new RegisterCompiledExpressionLanguagesPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `mergeVariables($variables, $moreVariables)`: an expression bound or
/// listed by several tags can read the variables of all of them, or any
/// variable when one of them doesn't list its variables.
fn merge_variables(variables: &Value, more: &Value) -> Value {
    let (Some(variables), Some(more)) = (variables.as_array(), more.as_array()) else {
        return Value::Null;
    };
    let mut merged: Vec<Value> = Vec::new();
    for variable in variables.values().chain(more.values()) {
        if !merged.iter().any(|known| known.identical(variable)) {
            merged.push(variable.clone());
        }
    }
    Value::Array(PhpArray::list(merged))
}

/// `removeServices($container)`.
fn remove_services(container: &mut ContainerBuilder) {
    container.remove_definition(COLLECTOR);
    container.remove_definition(CACHE_WARMER);
    container.remove_definition(LINT_COMMAND);
}

/// `getClass($container, $id)`.
fn get_class(container: &ContainerBuilder, id: &str) -> Result<Option<String>> {
    let mut definition = container.get_definition(id)?;
    let mut class = definition.class();
    while let Some(parent) = definition.parent() {
        definition = container.find_definition(&parent)?;
        class = class.or_else(|| definition.class());
    }
    let class = container
        .get_parameter_bag()
        .resolve_value(&class.map_or(Value::Null, Value::from), &[])?;
    Ok(class
        .to_php_string()
        .filter(|_| !class.is_null())
        .map(|class| class.to_string_lossy().into_owned()))
}

/// `$array[$key] ?? null` in nested arrays.
fn at(array: &PhpArray, keys: &[&Key]) -> Option<Value> {
    let (first, rest) = keys.split_first()?;
    let value = array.get(first).filter(|value| !value.is_null())?;
    if rest.is_empty() {
        return Some(value.clone());
    }
    at(value.as_array()?, rest)
}

/// `$array[$key][...] = $value`.
fn put(array: &mut PhpArray, keys: &[&Key], value: Value) {
    let Some((first, rest)) = keys.split_first() else {
        return;
    };
    if rest.is_empty() {
        array.insert((*first).clone(), value);
        return;
    }
    let mut nested = array
        .get(first)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    put(&mut nested, rest, value);
    array.insert((*first).clone(), Value::Array(nested));
}

/// What the tags give: `$attributes` and `$expressions`.
#[derive(Default)]
struct Collected {
    attributes: PhpArray,
    expressions: PhpArray,
}

impl Collected {
    fn read_tag(&mut self, id: &str, tag: &PhpArray) {
        let id = Key::from(id);
        let variables = tag
            .get(&Key::from("variables"))
            .cloned()
            .unwrap_or_default();
        let list = |name: &str| {
            tag.get(&Key::from(name))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        let pair = |bound: Option<&Value>, default: Value| {
            let bound = bound.and_then(Value::as_array);
            match bound {
                Some(bound) => (
                    bound.get(&Key::Int(0)).cloned().unwrap_or_default(),
                    bound.get(&Key::Int(1)).cloned().unwrap_or_default(),
                ),
                None => (default, variables.clone()),
            }
        };

        for (strings, name) in [(false, "attributes"), (true, "string_expressions")] {
            for (class, properties) in list(name).iter() {
                for property in properties.as_array().into_iter().flat_map(PhpArray::values) {
                    let property = Key::from_value(property).unwrap_or(Key::Int(0));
                    let path = [&id, class, &property];
                    let bound = at(&self.attributes, &path);
                    let (are_expressions, bound) = pair(bound.as_ref(), Value::Bool(strings));
                    let are_expressions = if strings {
                        Value::Bool(true)
                    } else {
                        are_expressions
                    };
                    let value = [are_expressions, merge_variables(&bound, &variables)];
                    put(
                        &mut self.attributes,
                        &path,
                        Value::Array(PhpArray::list(value)),
                    );
                }
            }
        }

        for expression in list("expressions").values() {
            let expression = Key::from_value(expression).unwrap_or(Key::Int(0));
            let path = [&id, &expression];
            let listed = at(&self.expressions, &path);
            let (listed_variables, mut sources) = match listed.as_ref().and_then(Value::as_array) {
                Some(listed) => (
                    listed.get(&Key::Int(0)).cloned().unwrap_or_default(),
                    listed
                        .get(&Key::Int(1))
                        .and_then(Value::as_array)
                        .map_or_else(Vec::new, |sources| sources.values().cloned().collect()),
                ),
                None => (variables.clone(), Vec::new()),
            };
            if let Some(source) = tag.get(&Key::from("source")).filter(|s| !s.is_null()) {
                sources.push(source.clone());
            }
            let value = [
                merge_variables(&listed_variables, &variables),
                Value::Array(PhpArray::list(sources)),
            ];
            put(
                &mut self.expressions,
                &path,
                Value::Array(PhpArray::list(value)),
            );
        }
    }
}

/// `preg_match('/^[\w.]++$/', $id)`: `$` also matches before a last line
/// feed.
fn is_file_name(id: &str) -> bool {
    let id = id.strip_suffix('\n').unwrap_or(id);
    !id.is_empty()
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.'))
}

impl CompilerPassInterface for RegisterCompiledExpressionLanguagesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let registry = container.class_registry();
        if !container.has_definition(COLLECTOR)
            || registry.class(COMPILED_EXPRESSION_LANGUAGE).is_none()
        {
            remove_services(container);
            return Ok(());
        }

        let debug = container.has_parameter("kernel.debug")
            && container.get_parameter("kernel.debug")?.is_truthy();
        let mut expression_languages = PhpArray::new();
        let mut files = PhpArray::new();
        let mut collected = Collected::default();

        let tagged = container.find_tagged_service_ids("expression_language.compiled", false)?;
        for (id, tags) in tagged.iter() {
            let class = get_class(container, id)?;
            let Some(r) = container.get_reflection_class(class.as_deref(), false)? else {
                return Err(Error::invalid_argument(format!(
                    "Class \"{}\" used for service \"{id}\" cannot be found.",
                    class.unwrap_or_default()
                )));
            };
            if !registry.is_a(&r.name, EXPRESSION_LANGUAGE) {
                return Err(Error::invalid_argument(format!(
                    "Service \"{id}\" tagged \"expression_language.compiled\" must be an instance of \"{EXPRESSION_LANGUAGE}\"."
                )));
            }

            // decorating in debug mode too keeps the class of the service the
            // same in every environment; the decorator is lazy so that the
            // expression language and its providers are created only when an
            // expression is used
            let file = if debug {
                Value::Null
            } else {
                let name = if is_file_name(id) {
                    id.to_owned()
                } else {
                    ContainerBuilder::hash(&Value::from(id))
                };
                Value::from(format!("%kernel.build_dir%/expression_language/{name}.php"))
            };
            let decorator = container.register(
                &format!(".{id}.compiled"),
                Some(COMPILED_EXPRESSION_LANGUAGE),
            )?;
            decorator.set_decorated_service(Some(id), None, 0, InvalidBehavior::Exception)?;
            decorator.set_arguments(PhpArray::list([
                Value::from(Reference::new(".inner")),
                file.clone(),
            ]));
            decorator.set_lazy(true);

            expression_languages.insert(id, Value::from(Reference::new(id)));
            if !debug {
                files.insert(id, file);
            }

            for tag in tags.values().filter_map(Value::as_array) {
                collected.read_tag(id, tag);
            }
        }

        if expression_languages.is_empty() {
            remove_services(container);
            return Ok(());
        }

        let mut controllers: Vec<Value> = Vec::new();
        let tagged = container.find_tagged_service_ids("controller.service_arguments", false)?;
        for (id, _) in tagged.iter() {
            if let Some(class) = get_class(container, id)? {
                let class = Value::from(class);
                if class.is_truthy() && !controllers.iter().any(|known| known.identical(&class)) {
                    controllers.push(class);
                }
            }
        }

        container
            .get_definition(COLLECTOR)?
            .replace_argument(0, Value::Array(PhpArray::list(controllers)))?
            .replace_argument(1, Value::Array(collected.attributes))?
            .replace_argument(2, Value::Array(collected.expressions))?;

        let languages = || Value::from(IteratorArgument::new(expression_languages.clone()));
        if !debug && container.has_definition(CACHE_WARMER) {
            container
                .get_definition(CACHE_WARMER)?
                .replace_argument(0, languages())?
                .replace_argument(1, Value::Array(files))?;
        } else {
            container.remove_definition(CACHE_WARMER);
        }

        if container.has_definition(LINT_COMMAND) {
            container
                .get_definition(LINT_COMMAND)?
                .replace_argument(0, languages())?;
        }
        Ok(())
    }
}
