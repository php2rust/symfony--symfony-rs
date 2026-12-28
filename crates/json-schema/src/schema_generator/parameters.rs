//! The schema of the arguments of a function.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema SchemaGenerator.php

use std::collections::HashMap;

use php2rs_compatibility_tools::value::reflection::{ParameterInfo, ParameterKind};
use php2rs_compatibility_tools::value::{PhpArray, php_array};
use phpdoc_parser::ParserConfig;
use phpdoc_parser::ast::php_doc::PhpDocTagValueNode;
use phpdoc_parser::lexer::Lexer;
use phpdoc_parser::parser::{ConstExprParser, PhpDocParser, TokenIterator, TypeParser};
use symfony_type_info::reflection::{Function, Subject};
use symfony_type_info::{Exception, Type, class_table};

use super::{Inner, Place, defaults, is_representable, wrap_reference_siblings};
use crate::array::spread;
use crate::attribute::JsonSchemaConstraint;
use crate::property_schema_enricher::AttributePropertySchemaEnricher;
use crate::{Configuration, DefinitionParent, Result, SchemaDocument};

/// A `\ReflectionParameter`: the parameter of a function or a method, with
/// what its source code says about it.
#[derive(Debug, Clone)]
pub struct Parameter<'a> {
    function: Function<'a>,
    info: &'a ParameterInfo,
    doc_comment: Option<String>,
    constraints: Vec<JsonSchemaConstraint>,
}

impl<'a> Parameter<'a> {
    /// A parameter without attributes. The doc comment of a method comes
    /// from the class table.
    pub fn new(function: Function<'a>, parameter: &'a ParameterInfo) -> Self {
        let doc_comment = match function {
            Function::Method(method) => class_table::get(&method.class).and_then(|class| {
                class
                    .source
                    .method_doc_comment(&method.name)
                    .map(str::to_owned)
            }),
            Function::Function { .. } => None,
        };
        Self {
            function,
            info: parameter,
            doc_comment,
            constraints: Vec::new(),
        }
    }

    /// All the parameters of a function (`getParameters()`).
    pub fn all(function: Function<'a>) -> Vec<Self> {
        function
            .info()
            .parameters
            .iter()
            .map(|parameter| Self::new(function, parameter))
            .collect()
    }

    /// `getDocComment()` of the function.
    #[must_use]
    pub fn with_doc_comment(mut self, doc_comment: &str) -> Self {
        self.doc_comment = Some(doc_comment.to_owned());
        self
    }

    /// The `#[JsonSchemaConstraint]` attributes of the parameter.
    #[must_use]
    pub fn with_constraints(mut self, constraints: Vec<JsonSchemaConstraint>) -> Self {
        self.constraints = constraints;
        self
    }

    /// `$parameter->getDeclaringClass()?->name`.
    fn declaring_class(&self) -> Option<&'a str> {
        match self.function {
            Function::Method(method) => Some(&method.class),
            Function::Function { scope_class, .. } => scope_class,
        }
    }
}

/// `getParameterDescriptions($function)`.
fn descriptions(doc_comment: &str) -> HashMap<String, String> {
    let config = ParserConfig::default();
    let const_expr_parser = ConstExprParser::new(config);
    let parser = PhpDocParser::new(
        config,
        TypeParser::new(config, const_expr_parser.clone()),
        const_expr_parser,
    );
    let mut tokens = TokenIterator::new(Lexer::new(config).tokenize(doc_comment), 0);
    let Ok(doc_node) = parser.parse(&mut tokens) else {
        return HashMap::new();
    };

    let tags = doc_node.get_tags_by_name("@param");
    let typed = tags.iter().filter_map(|tag| match &tag.value {
        PhpDocTagValueNode::Param(value) => Some((&value.parameter_name, &value.description)),
        _ => None,
    });
    let typeless = tags.iter().filter_map(|tag| match &tag.value {
        PhpDocTagValueNode::TypelessParam(value) => {
            Some((&value.parameter_name, &value.description))
        }
        _ => None,
    });

    typed
        .chain(typeless)
        .filter_map(|(name, description)| {
            // preg_replace('/\s+/', ' ') and trim(), without the /u flag:
            // ASCII white space
            let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r');
            let description = description
                .split(is_space)
                .filter(|word| !word.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let name = name.strip_prefix('$').unwrap_or(name);
            (!description.is_empty()).then(|| (name.to_owned(), description))
        })
        .collect()
}

impl Inner {
    /// `buildParametersSchema($parameters, $config, $document)`.
    pub(super) fn parameters_schema(
        &self,
        parameters: &[Parameter<'_>],
        config: &Configuration,
        document: &SchemaDocument,
    ) -> Result<PhpArray> {
        let mut schema = php_array!["type" => "object"];
        let mut properties = PhpArray::new();
        let mut required_names = PhpArray::new();
        let mut known_descriptions = HashMap::new();

        for source in parameters {
            let parameter = source.info;
            let subject = Subject::Parameter {
                function: source.function,
                parameter,
            };
            let ty = match self.type_resolver().resolve(&subject, None) {
                Ok(ty) => Some(ty),
                Err(Exception::Unsupported(_)) => None,
                Err(exception) => return Err(exception.into()),
            };

            if ty.as_ref().is_some_and(|ty| !is_representable(ty)) {
                continue;
            }

            let class = source.declaring_class();
            let mut parameter_schema = match ty {
                None => PhpArray::new(),
                Some(ty) => {
                    let ty = if parameter.kind == ParameterKind::Variadic {
                        Type::list(Some(ty))?
                    } else {
                        ty
                    };
                    let parent = class.map(|class| {
                        DefinitionParent::new(class, &parameter.name, config.clone(), None)
                    });
                    self.type_schema(
                        &ty,
                        Place {
                            config,
                            parent: parent.as_ref(),
                            document,
                        },
                    )?
                }
            };

            if let Some(default) = defaults::parameter_default(parameter)
                .and_then(|default| defaults::normalize(&default, &parameter_schema))
            {
                parameter_schema.insert("default", default);
            }

            let function = (class, source.function.info().name.as_str());
            let descriptions = known_descriptions
                .entry(function)
                .or_insert_with(|| source.doc_comment.as_deref().map_or_default(descriptions));
            if let Some(description) = descriptions.get(&parameter.name) {
                parameter_schema.insert("description", description.as_str().into());
            }

            let mut required = parameter.kind == ParameterKind::Required;
            for constraint in &source.constraints {
                parameter_schema = AttributePropertySchemaEnricher::apply_constraint(
                    constraint,
                    parameter_schema,
                    &config.dialect,
                );
                required = constraint.required().unwrap_or(required);
            }

            properties.insert(
                parameter.name.as_str(),
                wrap_reference_siblings(parameter_schema, &config.dialect).into(),
            );
            if properties.len() == 1 {
                // The place of the keyword in the schema.
                schema.insert("properties", PhpArray::new().into());
            }
            if required {
                required_names = spread(
                    &required_names,
                    &PhpArray::list([parameter.name.as_str().into()]),
                );
                schema.insert("required", required_names.clone().into());
            }
        }

        if !properties.is_empty() {
            schema.insert("properties", properties.into());
        }

        if !config.allow_extra_attributes {
            schema.insert("additionalProperties", false.into());
        }

        Ok(schema)
    }
}
