//! The declarations of PHP source, as PHP runs it when a test includes a
//! fixture file or `eval()`s code: namespaces and `use` imports,
//! classes, interfaces and traits (with their doc comments, methods,
//! constants and properties) linked into the engine's class table, and
//! the few other statements upstream's fixtures hold
//! (`class_alias()`, `eval()`, `throw new ...`).
//!
//! The source is parsed with mago-syntax. Any other statement is refused
//! with its location.
//!
//! Upstream: none

use std::sync::Arc;

use mago_span::HasSpan;
use mago_syntax::cst::{
    Argument, ArgumentList, AttributeList, Call, ClassLikeMember, Construct, Expression,
    Identifier, Literal, Method, Modifier, NamespaceBody, Program, Property, PropertyItem,
    Sequence, Statement, UseItems,
};
use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_rustfony_error_handler::engine::{
    self, ClassEntry, ClassKind, ConstantEntry, MethodEntry, Modifiers, PropertyEntry, Visibility,
};

/// Makes `include` declare what the files declare.
pub fn install() {
    engine::set_include_handler(Some(Arc::new(include_file)));
}

/// `include $file`.
pub fn include_file(file: &str) -> Result<bool, Thrown> {
    let Some(source) = php2rs_compatibility_tools::value::path::to_path(file.as_bytes())
        .and_then(|p| std::fs::read(p).ok())
    else {
        return Ok(false);
    };
    run(&source, file)?;
    Ok(true)
}

/// `eval($code)`, from the place `at` names.
pub fn eval(code: &str, at: &str) -> Result<(), Thrown> {
    let source = format!("<?php {code}");
    run(source.as_bytes(), &format!("{at} : eval()'d code"))
}

fn run(source: &[u8], file: &str) -> Result<(), Thrown> {
    let arena = mago_allocator::LocalArena::new();
    let program = mago_syntax::parser::parse_file_content(
        &arena,
        mago_database::file::FileId::zero(),
        source,
    );
    if let Some(error) = program.errors.first() {
        return Err(Thrown::new(
            "ParseError",
            format!("syntax error in {file}: {error}"),
            0,
        ));
    }
    let mut runner = Runner {
        program,
        file,
        namespace: String::new(),
        uses: Vec::new(),
    };
    runner.statements(&program.statements)
}

struct Runner<'p, 'a> {
    program: &'a Program<'a>,
    file: &'p str,
    namespace: String,
    /// `use` imports: lowercase alias, then the class name.
    uses: Vec<(String, String)>,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn unsupported(what: &str, file: &str, line: usize) -> Thrown {
    Thrown::new(
        "LogicException",
        format!("{what} is not supported here ({file}:{line})"),
        0,
    )
}

impl<'a> Runner<'_, 'a> {
    fn line(&self, offset: u32) -> usize {
        let end = (offset as usize).min(self.program.source_text.len());
        self.program.source_text[..end]
            .split(|b| *b == b'\n')
            .count()
    }

    fn doc(&self, node: &impl HasSpan) -> Option<String> {
        mago_syntax::comments::docblock::get_docblock_for_node(self.program, node.span())
            .map(|trivia| text(trivia.value))
    }

    fn source(&self, node: &impl HasSpan) -> String {
        let span = node.span();
        text(&self.program.source_text[span.start.offset as usize..span.end.offset as usize])
    }

    fn statements(&mut self, statements: &'a Sequence<'a, Statement<'a>>) -> Result<(), Thrown> {
        for statement in statements {
            self.statement(statement)?;
        }
        Ok(())
    }

    fn statement(&mut self, statement: &'a Statement<'a>) -> Result<(), Thrown> {
        match statement {
            Statement::OpeningTag(_)
            | Statement::ClosingTag(_)
            | Statement::Inline(_)
            | Statement::Noop(_) => Ok(()),
            Statement::Namespace(namespace) => {
                self.namespace = namespace.name.as_ref().map_or_default(|n| {
                    text(identifier_value(n))
                        .trim_start_matches('\\')
                        .to_owned()
                });
                self.uses.clear();
                match &namespace.body {
                    NamespaceBody::Implicit(body) => self.statements(&body.statements),
                    NamespaceBody::BraceDelimited(block) => self.statements(&block.statements),
                }
            }
            Statement::Use(r#use) => {
                let UseItems::Sequence(items) = &r#use.items else {
                    return Err(unsupported(
                        "a grouped use",
                        self.file,
                        self.line(r#use.span().start.offset),
                    ));
                };
                for item in &items.items {
                    let name = text(identifier_value(&item.name))
                        .trim_start_matches('\\')
                        .to_owned();
                    let alias = item.alias.as_ref().map_or_else(
                        || name.rsplit('\\').next().unwrap_or_default().to_owned(),
                        |a| text(a.identifier.value),
                    );
                    self.uses.push((alias.to_ascii_lowercase(), name));
                }
                Ok(())
            }
            Statement::Class(class) => {
                let mut entry = ClassEntry::class(&self.declared_name(class.name.value));
                for modifier in &class.modifiers {
                    match modifier {
                        Modifier::Abstract(_) => entry.modifiers.insert(Modifiers::ABSTRACT),
                        Modifier::Final(_) => entry.modifiers.insert(Modifiers::FINAL),
                        _ => {}
                    }
                }
                entry.parent = class
                    .extends
                    .as_ref()
                    .and_then(|e| e.types.iter().next())
                    .map(|i| self.resolve(i));
                if let Some(implements) = &class.implements {
                    entry.interfaces = implements.types.iter().map(|i| self.resolve(i)).collect();
                }
                entry.doc = self.doc(class);
                entry.attributes = self.attributes(&class.attribute_lists);
                self.members(&mut entry, &class.members)?;
                engine::link_class(entry)
            }
            Statement::Interface(interface) => {
                let mut entry = ClassEntry::class(&self.declared_name(interface.name.value))
                    .of_kind(ClassKind::Interface);
                if let Some(extends) = &interface.extends {
                    entry.interfaces = extends.types.iter().map(|i| self.resolve(i)).collect();
                }
                entry.doc = self.doc(interface);
                entry.attributes = self.attributes(&interface.attribute_lists);
                self.members(&mut entry, &interface.members)?;
                for method in &mut entry.methods {
                    method.modifiers.insert(Modifiers::ABSTRACT);
                }
                engine::link_class(entry)
            }
            Statement::Trait(r#trait) => {
                let mut entry = ClassEntry::class(&self.declared_name(r#trait.name.value))
                    .of_kind(ClassKind::Trait);
                entry.doc = self.doc(r#trait);
                entry.attributes = self.attributes(&r#trait.attribute_lists);
                self.members(&mut entry, &r#trait.members)?;
                engine::link_class(entry)
            }
            Statement::Expression(statement) => self.expression(statement.expression),
            other => Err(unsupported(
                "this statement",
                self.file,
                self.line(other.span().start.offset),
            )),
        }
    }

    fn expression(&mut self, expression: &'a Expression<'a>) -> Result<(), Thrown> {
        let line = self.line(expression.span().start.offset);
        match expression {
            Expression::Throw(throw) => {
                let Expression::Instantiation(new) = throw.exception else {
                    return Err(unsupported("this throw", self.file, line));
                };
                let Expression::Identifier(class) = new.class else {
                    return Err(unsupported("this throw", self.file, line));
                };
                let message = new
                    .argument_list
                    .as_ref()
                    .and_then(|a| strings(a).into_iter().next())
                    .unwrap_or_default();
                Err(Thrown::new(self.resolve(class), message, 0))
            }
            Expression::Construct(Construct::Eval(eval)) => {
                let Expression::Literal(Literal::String(code)) = eval.value else {
                    return Err(unsupported("this eval()", self.file, line));
                };
                let code = text(code.value.unwrap_or_default());
                self::eval(&code, &format!("{}({line})", self.file))
            }
            Expression::Call(Call::Function(call)) => {
                let Expression::Identifier(function) = call.function else {
                    return Err(unsupported("this call", self.file, line));
                };
                let function = text(identifier_value(function));
                let args = strings(&call.argument_list);
                match (function.trim_start_matches('\\'), args.as_slice()) {
                    ("class_alias", [original, alias]) => {
                        engine::lookup(original)?;
                        engine::class_alias(original, alias);
                        Ok(())
                    }
                    _ => Err(unsupported(&format!("{function}()"), self.file, line)),
                }
            }
            _ => Err(unsupported("this expression", self.file, line)),
        }
    }

    /// The name a declaration gets in the current namespace.
    fn declared_name(&self, name: &[u8]) -> String {
        let name = text(name);
        if self.namespace.is_empty() {
            name
        } else {
            format!("{}\\{name}", self.namespace)
        }
    }

    /// A class name as PHP resolves it in the current namespace.
    fn resolve(&self, identifier: &Identifier<'_>) -> String {
        let name = text(identifier_value(identifier));
        if let Identifier::FullyQualified(_) = identifier {
            return name.trim_start_matches('\\').to_owned();
        }
        if matches!(
            name.to_ascii_lowercase().as_str(),
            "self" | "static" | "parent"
        ) {
            return name;
        }
        let (first, rest) = name
            .split_once('\\')
            .map_or((name.as_str(), None), |(f, r)| (f, Some(r)));
        if let Some((_, imported)) = self
            .uses
            .iter()
            .find(|(alias, _)| *alias == first.to_ascii_lowercase())
        {
            return rest.map_or_else(|| imported.clone(), |rest| format!("{imported}\\{rest}"));
        }
        self.declared_name(name.as_bytes())
    }

    /// The class names of attributes.
    fn attributes(&self, lists: &Sequence<'_, AttributeList<'_>>) -> Vec<String> {
        lists
            .iter()
            .flat_map(|list| list.attributes.iter())
            .map(|attribute| self.resolve(&attribute.name))
            .collect()
    }

    /// A type as reflection prints it: class names resolved.
    fn r#type(&self, hint: &impl HasSpan) -> String {
        let source = self.source(hint);
        let mut out = String::new();
        let mut word = String::new();
        let flush = |word: &mut String, out: &mut String| {
            if word.is_empty() {
                return;
            }
            let builtin = [
                "array", "bool", "callable", "false", "float", "int", "iterable", "mixed", "never",
                "null", "object", "self", "static", "parent", "string", "true", "void",
            ]
            .contains(&word.to_ascii_lowercase().as_str());
            if builtin {
                out.push_str(&word.to_ascii_lowercase());
            } else if let Some(fully) = word.strip_prefix('\\') {
                out.push_str(fully);
            } else {
                let (first, rest) = word
                    .split_once('\\')
                    .map_or((word.as_str(), None), |(f, r)| (f, Some(r)));
                match self
                    .uses
                    .iter()
                    .find(|(alias, _)| *alias == first.to_ascii_lowercase())
                {
                    Some((_, imported)) => out.push_str(
                        &rest.map_or_else(|| imported.clone(), |r| format!("{imported}\\{r}")),
                    ),
                    None => out.push_str(&self.declared_name(word.as_bytes())),
                }
            }
            word.clear();
        };
        for c in source.chars() {
            if c.is_alphanumeric() || c == '_' || c == '\\' {
                word.push(c);
            } else if !c.is_whitespace() {
                flush(&mut word, &mut out);
                out.push(c);
            }
        }
        flush(&mut word, &mut out);
        out
    }

    fn members(
        &self,
        entry: &mut ClassEntry,
        members: &'a Sequence<'a, ClassLikeMember<'a>>,
    ) -> Result<(), Thrown> {
        for member in members {
            match member {
                ClassLikeMember::TraitUse(r#use) => {
                    for name in &r#use.trait_names {
                        entry.traits.push(self.resolve(name));
                    }
                }
                ClassLikeMember::Method(method) => {
                    entry.methods.push(self.method(method));
                    for parameter in &method.parameter_list.parameters {
                        if parameter.is_promoted_property() {
                            let mut promoted = modifiers(&parameter.modifiers);
                            promoted.insert(Modifiers::PROMOTED);
                            entry.properties.push(PropertyEntry {
                                name: variable(parameter.variable.name),
                                doc: self.doc(parameter),
                                visibility: visibility(&parameter.modifiers),
                                modifiers: promoted,
                                has_type: parameter.hint.is_some(),
                                attributes: self.attributes(&parameter.attribute_lists),
                            });
                        }
                    }
                }
                ClassLikeMember::Constant(constant) => {
                    let doc = self.doc(constant);
                    let r#type = constant.hint.as_ref().map(|h| self.r#type(h));
                    for item in &constant.items {
                        let value = match item.value {
                            Expression::Literal(Literal::String(s)) => {
                                Value::string(text(s.value.unwrap_or_default()).as_str())
                            }
                            _ => Value::Null,
                        };
                        entry.constants.push(ConstantEntry {
                            name: text(item.name.value),
                            doc: doc.clone(),
                            visibility: visibility(&constant.modifiers),
                            r#type: r#type.clone(),
                            value,
                            attributes: self.attributes(&constant.attribute_lists),
                        });
                    }
                }
                ClassLikeMember::Property(Property::Plain(property)) => {
                    let doc = self.doc(property);
                    for item in &property.items {
                        let name = match item {
                            PropertyItem::Abstract(item) => item.variable.name,
                            PropertyItem::Concrete(item) => item.variable.name,
                        };
                        entry.properties.push(PropertyEntry {
                            name: variable(name),
                            doc: doc.clone(),
                            visibility: visibility(&property.modifiers),
                            modifiers: modifiers(&property.modifiers),
                            has_type: property.hint.is_some(),
                            attributes: self.attributes(&property.attribute_lists),
                        });
                    }
                }
                other => {
                    return Err(unsupported(
                        "this class member",
                        self.file,
                        self.line(other.span().start.offset),
                    ));
                }
            }
        }
        Ok(())
    }

    fn method(&self, method: &'a Method<'a>) -> MethodEntry {
        let modifiers = &method.modifiers;
        MethodEntry {
            name: text(method.name.value),
            doc: self.doc(method),
            visibility: visibility(modifiers),
            modifiers: self::modifiers(modifiers),
            return_type: method
                .return_type_hint
                .as_ref()
                .map(|h| self.r#type(&h.hint)),
            parameters: method
                .parameter_list
                .parameters
                .iter()
                .map(|p| variable(p.variable.name))
                .collect(),
            attributes: self.attributes(&method.attribute_lists),
            parameter_attributes: method
                .parameter_list
                .parameters
                .iter()
                .map(|p| {
                    (
                        variable(p.variable.name),
                        self.attributes(&p.attribute_lists),
                    )
                })
                .filter(|(_, attributes)| !attributes.is_empty())
                .collect(),
            file: Some(self.file.to_owned()),
            start_line: u32::try_from(self.line(method.function.span.start.offset))
                .unwrap_or(u32::MAX),
        }
    }
}

/// A variable's name without `$`.
fn variable(name: &[u8]) -> String {
    text(name).trim_start_matches('$').to_owned()
}

fn identifier_value<'a>(identifier: &Identifier<'a>) -> &'a [u8] {
    match identifier {
        Identifier::Local(i) => i.value,
        Identifier::Qualified(i) => i.value,
        Identifier::FullyQualified(i) => i.value,
    }
}

/// The `static`, `final` and `abstract` modifiers.
fn modifiers(modifiers: &Sequence<'_, Modifier<'_>>) -> Modifiers {
    let mut found = Modifiers::default();
    for modifier in modifiers {
        match modifier {
            Modifier::Static(_) => found.insert(Modifiers::STATIC),
            Modifier::Final(_) => found.insert(Modifiers::FINAL),
            Modifier::Abstract(_) => found.insert(Modifiers::ABSTRACT),
            _ => {}
        }
    }
    found
}

fn visibility(modifiers: &Sequence<'_, Modifier<'_>>) -> Visibility {
    modifiers
        .iter()
        .find_map(|m| match m {
            Modifier::Protected(_) => Some(Visibility::Protected),
            Modifier::Private(_) => Some(Visibility::Private),
            Modifier::Public(_) => Some(Visibility::Public),
            _ => None,
        })
        .unwrap_or_default()
}

/// The string literals among the call's positional arguments.
fn strings(arguments: &ArgumentList<'_>) -> Vec<String> {
    arguments
        .arguments
        .iter()
        .filter_map(|argument| match argument {
            Argument::Positional(argument) => match argument.value {
                Expression::Literal(Literal::String(s)) => Some(text(s.value.unwrap_or_default())),
                _ => None,
            },
            Argument::Named(_) => None,
        })
        .collect()
}
