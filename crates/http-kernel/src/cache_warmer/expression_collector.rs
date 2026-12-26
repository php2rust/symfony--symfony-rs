//! Port of Symfony\Component\HttpKernel\CacheWarmer\ExpressionCollector.php
//! and CollectedExpression.php: the expressions that the attributes of
//! controllers hold, plus the ones listed in the configuration, for each
//! expression language that evaluates them.
//!
//! The controllers' attributes come from a class registry; the constructor
//! registered for an attribute's class makes its object.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel CacheWarmer/ExpressionCollector.php CacheWarmer/CollectedExpression.php

use std::sync::{Arc, OnceLock};

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_dependency_injection::class_metadata::{AttributeMetadata, ClassRegistry, Visibility};
use symfony_dependency_injection::compiler::{attribute_is_a, class_methods};
use symfony_dependency_injection::{Error, attribute};
use symfony_expression_language::Expression;

/// `CollectedExpression`: an expression held by an attribute of a
/// controller or listed in the configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct CollectedExpression {
    /// `Expression|string $expression`.
    pub expression: Value,
    /// The variables the expression can read, or `None` when any variable
    /// is allowed.
    pub variables: Option<Vec<String>>,
    /// Where the expression comes from, e.g. `the "if" option of #[Cache] on
    /// "App\Controller\BlogController::show()"`.
    pub source: String,
}

impl CollectedExpression {
    /// `(string) $this->expression`.
    pub fn text(&self) -> PhpString {
        match Expression::of(&self.expression) {
            Some(expression) => expression.as_php_string().clone(),
            None => self.expression.to_php_string().unwrap_or_default(),
        }
    }
}

#[derive(Debug, Default)]
struct Instances {
    /// `list<array{object, string}>`.
    instances: Vec<(Value, String)>,
    /// `list<array{string, \Throwable}>`.
    errors: Vec<(String, Error)>,
}

/// `ExpressionCollector` (internal).
#[derive(Debug)]
pub struct ExpressionCollector {
    registry: Arc<ClassRegistry>,
    controllers: Vec<String>,
    attributes: PhpArray,
    expressions: PhpArray,
    instances: OnceLock<Instances>,
}

impl ExpressionCollector {
    /// `ExpressionCollector::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\CacheWarmer\\ExpressionCollector";

    /// `new ExpressionCollector($controllers, $attributes, $expressions)`,
    /// with the classes of `registry`.
    ///
    /// `attributes`: `array<string, array<class-string, array<string,
    /// array{bool, list<string>|null}>>>`, the properties of controller
    /// attributes that hold expressions, mapped to whether their strings are
    /// expressions too and to the variables these expressions can read, by
    /// the id of the expression language. `expressions`: `array<string,
    /// array<string, array{list<string>|null, list<string>}>>`, more
    /// expressions, mapped to the variables they can read and to where they
    /// are listed.
    pub fn new(
        registry: Arc<ClassRegistry>,
        controllers: Vec<String>,
        attributes: PhpArray,
        expressions: PhpArray,
    ) -> Self {
        Self {
            registry,
            controllers,
            attributes,
            expressions,
            instances: OnceLock::new(),
        }
    }

    /// `getAttributeExpressions($expressionLanguageId)`: the expressions
    /// that the attributes of controllers hold for an expression language.
    pub fn get_attribute_expressions(
        &self,
        expression_language_id: &str,
    ) -> Vec<CollectedExpression> {
        let mut collected = Vec::new();
        for (class, properties) in array_at(&self.attributes, expression_language_id).iter() {
            let class = key_text(class);
            for (instance, location) in &self.instances().instances {
                let Some(object) = instance.as_object().filter(|o| {
                    o.class().eq_ignore_ascii_case(&class)
                        || o.instance_of(&class)
                        || self.registry.is_a(o.class(), &class)
                }) else {
                    continue;
                };
                let values = object.properties();
                for (property, options) in
                    properties.as_array().into_iter().flat_map(PhpArray::iter)
                {
                    let strings_are_expressions = entry(options, 0).is_truthy();
                    let variables = names(&entry(options, 1));
                    let source = format!(
                        "the \"{}\" option of #[{}] on {location}",
                        key_text(property),
                        get_short_name(object.class())
                    );
                    let value = values.get(property).cloned().unwrap_or_default();

                    let found = if strings_are_expressions && matches!(value, Value::String(_)) {
                        vec![value]
                    } else {
                        let mut found = Vec::new();
                        find_expressions(&value, &mut found);
                        found
                    };
                    collected.extend(found.into_iter().map(|expression| CollectedExpression {
                        expression,
                        variables: variables.clone(),
                        source: source.clone(),
                    }));
                }
            }
        }
        collected
    }

    /// `getListedExpressions($expressionLanguageId)`: the expressions
    /// listed in the configuration for an expression language.
    pub fn get_listed_expressions(&self, expression_language_id: &str) -> Vec<CollectedExpression> {
        array_at(&self.expressions, expression_language_id)
            .iter()
            .map(|(expression, options)| {
                let sources = names(&entry(options, 1)).unwrap_or_default();
                CollectedExpression {
                    expression: Value::from(key_text(expression)),
                    variables: names(&entry(options, 0)),
                    source: if sources.is_empty() {
                        format!(
                            "the expressions listed for the \"{expression_language_id}\" service"
                        )
                    } else {
                        sources.join(" and ")
                    },
                }
            })
            .collect()
    }

    /// `getErrors()`: the errors thrown when instantiating the attributes
    /// of controllers that hold expressions, with where these attributes
    /// are.
    pub fn get_errors(&self) -> &[(String, Error)] {
        &self.instances().errors
    }

    /// `getInstances()`.
    fn instances(&self) -> &Instances {
        self.instances.get_or_init(|| {
            let mut out = Instances::default();
            let classes: Vec<String> = self
                .attributes
                .values()
                .filter_map(Value::as_array)
                .flat_map(PhpArray::keys)
                .map(key_text)
                .collect();
            if classes.is_empty() {
                return out;
            }

            for controller in &self.controllers {
                let Some(class) = self.registry.class(controller) else {
                    continue;
                };
                self.instantiate(
                    &class.attributes,
                    &format!("\"{controller}\""),
                    &classes,
                    &mut out,
                );

                for (_, method) in class_methods(&self.registry, &class) {
                    if method.visibility != Visibility::Public {
                        continue;
                    }
                    let location = format!("\"{controller}::{}()\"", method.name);
                    self.instantiate(&method.attributes, &location, &classes, &mut out);
                    for parameter in &method.parameters {
                        let location =
                            format!("the \"${}\" argument of {location}", parameter.name);
                        self.instantiate(&parameter.attributes, &location, &classes, &mut out);
                    }
                }
            }
            out
        })
    }

    fn instantiate(
        &self,
        attributes: &[AttributeMetadata],
        location: &str,
        classes: &[String],
        out: &mut Instances,
    ) {
        for attribute in attributes {
            let name = attribute.class.trim_start_matches('\\');
            // attributes whose class doesn't exist are ignored when the
            // controller runs too
            if self.registry.class(name).is_none()
                || !classes
                    .iter()
                    .any(|class| attribute_is_a(&self.registry, name, class))
            {
                continue;
            }

            match attribute::new_instance_in(&self.registry, attribute) {
                Ok(instance) => out.instances.push((instance, location.to_owned())),
                Err(e) => out
                    .errors
                    .push((format!("#[{}] on {location}", get_short_name(name)), e)),
            }
        }
    }
}

/// `findExpressions($value)`.
fn find_expressions(value: &Value, found: &mut Vec<Value>) {
    if Expression::of(value).is_some() {
        found.push(value.clone());
    } else if let Value::Array(array) = value {
        for item in array.values() {
            find_expressions(item, found);
        }
    }
}

/// `getShortName($class)`.
fn get_short_name(class: &str) -> &str {
    class.rsplit('\\').next().unwrap_or(class)
}

fn array_at(array: &PhpArray, key: &str) -> PhpArray {
    array
        .get(&Key::from(key))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn entry(options: &Value, index: i64) -> Value {
    options
        .as_array()
        .and_then(|options| options.get(&Key::Int(index)))
        .cloned()
        .unwrap_or_default()
}

fn key_text(key: &Key) -> String {
    key.to_value()
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// `list<string>|null`.
fn names(value: &Value) -> Option<Vec<String>> {
    Some(
        value
            .as_array()?
            .values()
            .filter_map(Value::to_php_string)
            .map(|name| name.to_string_lossy().into_owned())
            .collect(),
    )
}
