//! Port of Symfony\Component\Translation\Extractor\Visitor\CallResolver.php:
//! the expressions returned by the methods a call may run, when the class
//! of the object they are called on is known: `$this`, `self`, `static`,
//! typed parameters and properties, instantiations, enum cases and methods
//! declaring their return type.
//!
//! PHP finds the classes by reflection. Here a class is read from the PHP
//! file the caller's class finder gives for it, or from a file in the
//! extracted paths that has the class's short name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Extractor/Visitor/CallResolver.php

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::ByExpression;
use crate::extractor::php_ast::{
    AssignedValue, ClassKind, ClassLike, ClassRef, Expr, ExprId, File, Type,
};

/// `realpath($path)`.
pub fn real_path(path: &[u8]) -> Option<PathBuf> {
    php2rs_compatibility_tools::value::path::to_path(
        &php2rs_compatibility_tools::value::path::realpath(path)?,
    )
}

/// A PHP class autoloader: the class name to the file that declares it.
pub type ClassFinder = Arc<dyn Fn(&[u8]) -> Option<PathBuf> + Send + Sync>;

/// How many parents, traits and constants are followed (a class that is
/// its own parent does not load in PHP).
const MAX_DEPTH: usize = 64;

/// A class-like and the file that declares it.
#[derive(Clone)]
struct Class {
    file: Arc<File>,
    index: usize,
}

impl Class {
    fn declaration(&self) -> Option<&ClassLike> {
        self.file.class_likes.get(self.index)
    }
}

/// What `\ReflectionMethod` says of a method.
struct FoundMethod {
    return_type: Type,
    /// The class that has it (the one using a trait, not the trait).
    class: Vec<u8>,
    /// Its file and the expressions it returns.
    returned: Option<(Arc<File>, Vec<ExprId>)>,
}

/// The value of a class constant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstantValue {
    String(Vec<u8>),
    /// An enum case, with its enum.
    Case(Vec<u8>),
}

/// `CallResolver`, with the classes read during one `extract()`.
pub struct CallResolver {
    finder: Option<ClassFinder>,
    /// `PhpAstExtractor::$extractedPaths`.
    extracted_paths: Vec<PathBuf>,
    /// The PHP files in the extracted paths, by name without extension.
    index: OnceCell<HashMap<Vec<u8>, Vec<PathBuf>>>,
    /// `PhpAstExtractor::$parsedFiles`.
    parsed_files: RefCell<HashMap<PathBuf, Option<Arc<File>>>>,
    /// The classes found, by lowercase name.
    classes: RefCell<HashMap<Vec<u8>, Option<Class>>>,
    /// `$variableClassNames`, by the variable's file and number.
    variable_class_names: ByExpression,
}

impl CallResolver {
    pub fn new(finder: Option<ClassFinder>, extracted_paths: Vec<PathBuf>) -> Self {
        Self {
            finder,
            extracted_paths,
            index: OnceCell::new(),
            parsed_files: RefCell::default(),
            classes: RefCell::default(),
            variable_class_names: RefCell::default(),
        }
    }

    /// `getReturnedValues()`: the expressions returned by the methods a
    /// call may run, each with its file.
    pub fn returned_values(&self, file: &Arc<File>, call: ExprId) -> Vec<(Arc<File>, ExprId)> {
        self.methods(file, call)
            .into_iter()
            .filter_map(|(_, method)| method.returned)
            .filter(|(file, _)| self.is_extracted(&file.path))
            .flat_map(|(file, returned)| {
                returned
                    .into_iter()
                    .map(move |expression| (Arc::clone(&file), expression))
            })
            .collect()
    }

    /// `getMethods()`: the called methods, with the class they are called
    /// on.
    fn methods(&self, file: &Arc<File>, call: ExprId) -> Vec<(Vec<u8>, FoundMethod)> {
        let Expr::MethodCall {
            on,
            method: Some(method),
            class,
        } = file.expression(call)
        else {
            return Vec::new();
        };
        let class = class.as_ref().map(super::super::php_ast::Name::to_bytes);
        let mut called: Vec<Vec<u8>> = Vec::new();
        for name in self.referred(file, on, class) {
            if !called.contains(&name) {
                called.push(name);
            }
        }
        called
            .into_iter()
            .filter_map(|name| Some((self.find_method(&name, method, 0)?, name)))
            .map(|(method, name)| (name, method))
            .collect()
    }

    /// `getClassNames()` of a `Node\Name|Node\Expr`.
    fn referred(&self, file: &Arc<File>, on: &ClassRef, class: Option<&[u8]>) -> Vec<Vec<u8>> {
        match on {
            ClassRef::Name(name) => self.named(name.to_bytes(), class),
            ClassRef::Expr(expression) => self.class_names(file, *expression, class),
        }
    }

    /// `getClassNames()` of a `Node\Name`.
    fn named(&self, name: &[u8], class: Option<&[u8]>) -> Vec<Vec<u8>> {
        match name.to_ascii_lowercase().as_slice() {
            b"self" | b"static" => class.map(<[u8]>::to_vec).into_iter().collect(),
            b"parent" => class
                .and_then(|class| self.parent(class))
                .into_iter()
                .collect(),
            _ => vec![name.to_vec()],
        }
    }

    /// `get_parent_class()` of a class that exists.
    fn parent(&self, class: &[u8]) -> Option<Vec<u8>> {
        let class = self.class(class)?;
        let declaration = class.declaration()?;
        declaration
            .parent
            .as_ref()
            .filter(|_| declaration.kind == ClassKind::Class)
            .map(|parent| parent.0.clone())
    }

    /// `getClassNames()` of a type declaration.
    fn declared(&self, r#type: &Type, class: Option<&[u8]>) -> Vec<Vec<u8>> {
        match r#type {
            Type::Name(name) => self.named(name.to_bytes(), class),
            Type::Union(types) => types
                .iter()
                .flat_map(|r#type| self.declared(r#type, class))
                .collect(),
            Type::Other => Vec::new(),
        }
    }

    /// `getClassNames()` of an expression: the classes of the objects it
    /// may evaluate to.
    fn class_names(
        &self,
        file: &Arc<File>,
        expression: ExprId,
        class: Option<&[u8]>,
    ) -> Vec<Vec<u8>> {
        match file.expression(expression) {
            Expr::Variable { name, .. } if name == b"this" => {
                class.map(<[u8]>::to_vec).into_iter().collect()
            }
            Expr::Variable { values, .. } => {
                let key = (file.serial, expression);
                if let Some(names) = self.variable_class_names.borrow().get(&key) {
                    return names.clone();
                }
                let mut names: Vec<Vec<u8>> = Vec::new();
                for value in values {
                    let value_names = match value {
                        AssignedValue::Expr(value) => self.class_names(file, *value, class),
                        AssignedValue::Param(r#type) => self.declared(r#type, class),
                    };
                    for name in value_names {
                        if !names.contains(&name) {
                            names.push(name);
                        }
                    }
                }
                self.variable_class_names
                    .borrow_mut()
                    .insert(key, names.clone());
                names
            }
            Expr::New(Some(name)) => self.named(name.to_bytes(), class),
            // enum cases
            Expr::ClassConstant {
                class: on,
                name: Some(name),
                ..
            } => self
                .referred(file, on, class)
                .iter()
                .filter_map(|class| match self.constant(class, name) {
                    Some(ConstantValue::Case(r#enum)) => Some(r#enum),
                    _ => None,
                })
                .collect(),
            Expr::MethodCall { .. } => self
                .methods(file, expression)
                .iter()
                .flat_map(|(called_on, method)| {
                    type_names(&method.return_type, &method.class, called_on)
                })
                .collect(),
            Expr::Property {
                object,
                name: Some(name),
            } => self
                .class_names(file, *object, class)
                .iter()
                .filter_map(|class| Some((self.find_property(class, name, 0)?, class)))
                .flat_map(|((r#type, declaring), class)| type_names(&r#type, &declaring, class))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// `new \ReflectionMethod($class, $method)`.
    fn find_method(&self, class: &[u8], method: &[u8], depth: usize) -> Option<FoundMethod> {
        if depth > MAX_DEPTH {
            return None;
        }
        let found = self.class(class)?;
        let declaration = found.declaration()?;
        let own = &declaration.name.0;
        if let Some(method) = declaration
            .methods
            .iter()
            .find(|own| own.name.eq_ignore_ascii_case(method))
        {
            return Some(FoundMethod {
                return_type: method.return_type.clone(),
                class: own.clone(),
                returned: Some((Arc::clone(&found.file), method.returned.clone())),
            });
        }
        // the methods every enum has
        if declaration.kind == ClassKind::BackedEnum
            && [&b"from"[..], b"tryFrom"]
                .iter()
                .any(|name| name.eq_ignore_ascii_case(method))
        {
            return Some(FoundMethod {
                return_type: Type::Name(crate::extractor::php_ast::Name(b"static".to_vec())),
                class: own.clone(),
                returned: None,
            });
        }
        for alias in &declaration.method_aliases {
            if !alias.alias.eq_ignore_ascii_case(method) {
                continue;
            }
            let traits = match &alias.r#trait {
                Some(name) => std::slice::from_ref(name),
                None => &declaration.traits,
            };
            if let Some(method) = traits
                .iter()
                .find_map(|name| self.find_method(&name.0, &alias.method, depth + 1))
            {
                return Some(FoundMethod {
                    return_type: method.return_type,
                    class: own.clone(),
                    // the trait has no method with this name, so upstream finds no returned values
                    returned: None,
                });
            }
        }
        for name in &declaration.traits {
            if declaration.excluded_methods.iter().any(|(excluded, of)| {
                excluded.0.eq_ignore_ascii_case(&name.0) && of.eq_ignore_ascii_case(method)
            }) {
                continue;
            }
            if let Some(method) = self.find_method(&name.0, method, depth + 1) {
                return Some(FoundMethod {
                    class: own.clone(),
                    ..method
                });
            }
        }
        declaration
            .parent
            .iter()
            .chain(&declaration.interfaces)
            .find_map(|parent| self.find_method(&parent.0, method, depth + 1))
    }

    /// `new \ReflectionProperty($class, $name)`: its type and its class.
    fn find_property(&self, class: &[u8], name: &[u8], depth: usize) -> Option<(Type, Vec<u8>)> {
        if depth > MAX_DEPTH {
            return None;
        }
        let found = self.class(class)?;
        let declaration = found.declaration()?;
        if let Some(property) = declaration
            .properties
            .iter()
            // a parent's private properties are not the class's
            .find(|property| property.name == name && !(depth > 0 && property.is_private))
        {
            return Some((property.r#type.clone(), declaration.name.0.clone()));
        }
        declaration
            .traits
            .iter()
            .find_map(|r#trait| self.find_trait_property(&r#trait.0, name, depth))
            .map(|r#type| (r#type, declaration.name.0.clone()))
            .or_else(|| {
                declaration
                    .parent
                    .iter()
                    .chain(&declaration.interfaces)
                    .find_map(|parent| self.find_property(&parent.0, name, depth + 1))
            })
    }

    /// A property a class with this `depth` has from a trait.
    fn find_trait_property(&self, r#trait: &[u8], name: &[u8], depth: usize) -> Option<Type> {
        if depth > MAX_DEPTH {
            return None;
        }
        let found = self.class(r#trait)?;
        let declaration = found.declaration()?;
        declaration
            .properties
            .iter()
            .find(|property| property.name == name)
            .filter(|property| !(depth > 0 && property.is_private))
            .map(|property| property.r#type.clone())
            .or_else(|| {
                declaration
                    .traits
                    .iter()
                    .find_map(|used| self.find_trait_property(&used.0, name, depth + 1))
            })
    }

    /// `new \ReflectionClassConstant($class, $name)` and its value, when it
    /// is a string or an enum case.
    pub fn constant(&self, class: &[u8], name: &[u8]) -> Option<ConstantValue> {
        self.find_constant(class, name, false, 0)
    }

    fn find_constant(
        &self,
        class: &[u8],
        name: &[u8],
        inherited: bool,
        depth: usize,
    ) -> Option<ConstantValue> {
        if depth > MAX_DEPTH {
            return None;
        }
        let found = self.class(class)?;
        let declaration = found.declaration()?;
        if declaration.cases.iter().any(|case| case == name) {
            return Some(ConstantValue::Case(declaration.name.0.clone()));
        }
        if let Some(constant) = declaration
            .constants
            .iter()
            .find(|constant| constant.name == name && !(inherited && constant.is_private))
        {
            return self.evaluate(&found, constant.value, depth + 1);
        }
        declaration
            .traits
            .iter()
            .find_map(|r#trait| self.find_constant(&r#trait.0, name, false, depth + 1))
            .or_else(|| {
                declaration
                    .parent
                    .iter()
                    .chain(&declaration.interfaces)
                    .find_map(|parent| self.find_constant(&parent.0, name, true, depth + 1))
            })
    }

    /// The value of a constant expression of `class`.
    fn evaluate(&self, class: &Class, value: ExprId, depth: usize) -> Option<ConstantValue> {
        let string = |value: ExprId| match self.evaluate(class, value, depth + 1) {
            Some(ConstantValue::String(value)) => Some(value),
            _ => None,
        };
        match class.file.expression(value) {
            Expr::String(value) => Some(ConstantValue::String(value.clone())),
            Expr::Concat(left, right) => {
                let mut value = string(*left)?;
                value.extend(string(*right)?);
                Some(ConstantValue::String(value))
            }
            Expr::ClassConstant {
                class: ClassRef::Name(name),
                name: Some(constant),
                ..
            } => {
                let names = self.named(name.to_bytes(), Some(&class.declaration()?.name.0));
                self.find_constant(names.first()?, constant, false, depth + 1)
            }
            _ => None,
        }
    }

    /// The class with this name.
    fn class(&self, name: &[u8]) -> Option<Class> {
        let name = name.strip_prefix(b"\\").unwrap_or(name);
        let key = name.to_ascii_lowercase();
        if let Some(class) = self.classes.borrow().get(&key) {
            return class.clone();
        }
        let class = self.find_class(name);
        self.classes.borrow_mut().insert(key, class.clone());
        class
    }

    fn find_class(&self, name: &[u8]) -> Option<Class> {
        let found = self.finder.as_ref().and_then(|finder| finder(name));
        if let Some(class) = found.and_then(|path| self.declared_in(&path, name)) {
            return Some(class);
        }
        let short_name = name.rsplit(|b| *b == b'\\').next()?;
        self.index()
            .get(short_name)?
            .iter()
            .find_map(|path| self.declared_in(path, name))
    }

    /// The class, if the file declares it.
    fn declared_in(&self, path: &Path, name: &[u8]) -> Option<Class> {
        let file = self.parse(path)?;
        let index = file
            .class_likes
            .iter()
            .position(|class| class.name.0.eq_ignore_ascii_case(name))?;
        Some(Class { file, index })
    }

    /// `parseDeclaringFile()`, with the file's real path.
    fn parse(&self, path: &Path) -> Option<Arc<File>> {
        let path = real_path(&php2rs_compatibility_tools::value::path::from_path(path))?;
        if let Some(file) = self.parsed_files.borrow().get(&path) {
            return file.clone();
        }
        let file = std::fs::read(&path)
            .ok()
            .and_then(|content| File::parse(&path, &content))
            .map(Arc::new);
        self.parsed_files.borrow_mut().insert(path, file.clone());
        file
    }

    /// `PhpAstExtractor::isExtracted()`: whether messages of a file's
    /// methods are extracted, which those of vendor packages are not.
    fn is_extracted(&self, file: &Path) -> bool {
        self.extracted_paths
            .iter()
            .any(|path| file.starts_with(path))
    }

    /// The PHP files in the extracted paths. A path that cannot be read
    /// has none.
    fn index(&self) -> &HashMap<Vec<u8>, Vec<PathBuf>> {
        self.index.get_or_init(|| {
            let mut files = Vec::new();
            for path in &self.extracted_paths {
                if path.is_file() {
                    files.push(path.clone());
                    continue;
                }
                let mut finder = symfony_finder::Finder::new();
                finder.files().name("*.php");
                if finder
                    .r#in(php2rs_compatibility_tools::value::path::from_path(path).as_slice())
                    .is_err()
                {
                    continue;
                }
                let Ok(found) = finder.get_iterator() else {
                    continue;
                };
                files.extend(found.filter_map(Result::ok).filter_map(|file| {
                    php2rs_compatibility_tools::value::path::to_path(file.get_pathname())
                }));
            }
            let mut index: HashMap<Vec<u8>, Vec<PathBuf>> = HashMap::new();
            for file in files {
                if let Some(name) = file.file_stem() {
                    index
                        .entry(name.as_encoded_bytes().to_vec())
                        .or_default()
                        .push(file);
                }
            }
            index
        })
    }
}

/// `getTypeNames($type, $self, $static)`: the classes of a reflected type.
fn type_names(r#type: &Type, self_class: &[u8], static_class: &[u8]) -> Vec<Vec<u8>> {
    match r#type {
        Type::Name(name) => match name.to_bytes().to_ascii_lowercase().as_slice() {
            b"self" => vec![self_class.to_vec()],
            b"static" => vec![static_class.to_vec()],
            _ => vec![name.0.clone()],
        },
        Type::Union(types) => types
            .iter()
            .flat_map(|r#type| type_names(r#type, self_class, static_class))
            .collect(),
        Type::Other => Vec::new(),
    }
}
