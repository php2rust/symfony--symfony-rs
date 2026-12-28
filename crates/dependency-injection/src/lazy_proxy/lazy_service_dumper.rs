//! Port of Symfony\Component\DependencyInjection\LazyProxy\PhpDumper\LazyServiceDumper.php:
//! whether a lazy definition gets a proxy or a ghost, and the proxy's
//! class.
//!
//! `getProxyCode()` writes the PHP text of a proxy class; here
//! [`LazyServiceDumper::get_proxy_code`] gives that class's name, parent,
//! interfaces and methods instead, with the same checks of the `proxy`
//! tags and of `ProxyHelper::generateLazyProxy()`. The class does not
//! list `LazyObjectInterface`, which only the PHP text needs.
//! `getProxyFactoryCode()` (PHP text) is not ported.
//!
//! `new \ReflectionClass($class)->newLazyGhost()` succeeds, as PHP 8.4
//! decides it, for a concrete class that is `stdClass` or that extends
//! no internal class.
//!
//! Upstream: symfony/dependency-injection LazyProxy/PhpDumper/LazyServiceDumper.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Key, Value};
use symfony_config::resource::xxh128;

use super::{DumperInterface, ProxyKind};
use crate::class_metadata::{ClassKind, ClassMetadata, ClassRegistry};
use crate::definition::Definition;
use crate::exception::{Error, ErrorKind, Result};

/// The class `getProxyCode()` declares for a proxy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyCode {
    /// The proxy class's name.
    pub class: String,
    /// The class it extends.
    pub parent: Option<String>,
    /// The interfaces it implements.
    pub interfaces: Vec<String>,
    /// Every class and interface it is an instance of.
    pub ancestors: Vec<String>,
    /// The methods it forwards to the real instance.
    pub methods: Vec<String>,
}

/// `LazyServiceDumper`.
#[derive(Clone)]
pub struct LazyServiceDumper {
    classes: Arc<ClassRegistry>,
    salt: String,
}

impl LazyServiceDumper {
    /// `new LazyServiceDumper($salt)`, over the classes PHP would load.
    pub fn new(classes: Arc<ClassRegistry>, salt: &str) -> Self {
        Self {
            classes,
            salt: salt.to_owned(),
        }
    }

    /// `getProxyClass($definition, $asGhostObject)`.
    pub fn get_proxy_class(
        &self,
        definition: &Definition,
        as_ghost_object: bool,
    ) -> Result<String> {
        let class = self.reflect(definition)?;
        if as_ghost_object {
            return Ok(class.name.clone());
        }
        if !definition.has_tag("proxy") && !is_abstract(&class) && !self.extends_internal(&class) {
            return Ok(class.name.clone());
        }
        let defined = definition.class().unwrap_or_default();
        let short = defined.rsplit('\\').next().unwrap_or_default();
        let tags = serialize(&Value::Array(definition.tag("proxy")));
        let mut data = format!("{}+{}+", self.salt, class.name).into_bytes();
        data.extend_from_slice(tags.as_bytes());
        let hex = String::from_utf8_lossy(&xxh128(&data)).into_owned();
        let suffix = hex.get(hex.len().saturating_sub(7)..).unwrap_or_default();
        let mut chars = suffix.chars();
        let suffix: String = chars
            .next()
            .map(|first| first.to_ascii_uppercase())
            .into_iter()
            .chain(chars)
            .collect();
        Ok(format!("{short}Proxy{suffix}"))
    }

    /// `getProxyCode($definition, $id)`: the proxy class, or `None` where
    /// the PHP text is empty (a ghost, or a native proxy of the class).
    pub fn get_proxy_code(
        &self,
        definition: &Definition,
        id: Option<&str>,
    ) -> Result<Option<ProxyCode>> {
        let shown = id.map_or_else(|| definition.class().unwrap_or_default(), str::to_owned);
        let Some(kind) = self.is_proxy_candidate(definition, id)? else {
            return Err(Error::invalid_argument(format!(
                "Cannot instantiate lazy proxy for service \"{shown}\"."
            )));
        };
        let proxy_class = self.get_proxy_class(definition, kind == ProxyKind::Ghost)?;
        let class = self.reflect(definition)?;
        if kind == ProxyKind::Ghost {
            return Ok(None);
        }
        let defined = definition.class().unwrap_or_default();
        if defined.trim_start_matches('\\') == proxy_class {
            return Ok(None);
        }
        let mut interfaces: Vec<Arc<ClassMetadata>> = Vec::new();
        let mut parent = Some(class.clone());
        if definition.has_tag("proxy") {
            let tags = definition.tag("proxy");
            for tag in tags.values() {
                let interface = match tag.as_array().and_then(|t| t.get(&Key::from("interface"))) {
                    Some(Value::String(interface)) => interface.to_string_lossy().into_owned(),
                    _ => {
                        return Err(Error::invalid_argument(format!(
                            "Invalid definition for service \"{shown}\": the \"interface\" attribute is missing on a \"proxy\" tag."
                        )));
                    }
                };
                let found = self.class(&interface);
                if !found.as_ref().is_some_and(|f| f.is_interface()) {
                    if !found.as_ref().is_some_and(|f| is_class(f)) {
                        return Err(Error::invalid_argument(format!(
                            "Invalid \"proxy\" tag for service \"{shown}\": \"{interface}\" is neither a class nor an interface."
                        )));
                    }
                    if tags.len() > 1 {
                        return Err(Error::invalid_argument(format!(
                            "Invalid \"proxy\" tag for service \"{shown}\": several \"proxy\" tags found but \"{interface}\" is not an interface."
                        )));
                    }
                }
                if defined != "object" && !self.classes.is_a(&class.name, &interface) {
                    return Err(Error::invalid_argument(format!(
                        "Invalid \"proxy\" tag for service \"{shown}\": class \"{defined}\" doesn't implement \"{interface}\"."
                    )));
                }
                if let Some(found) = found {
                    interfaces.push(found);
                }
            }
            parent = if interfaces.len() == 1 && !interfaces[0].is_interface() {
                interfaces.pop()
            } else {
                None
            };
        } else if class.is_interface() {
            interfaces = vec![class];
            parent = None;
        }
        self.check_proxy_parent(parent.as_deref()).map_err(|e| {
            Error::invalid_argument(format!(
                "Cannot generate lazy proxy for service \"{shown}\"."
            ))
            .with_previous(e)
        })?;
        Ok(Some(self.proxy_code(
            proxy_class,
            parent.as_deref(),
            &interfaces,
        )))
    }

    /// The checks of `ProxyHelper::generateLazyProxy()` on the class a
    /// proxy extends.
    fn check_proxy_parent(&self, parent: Option<&ClassMetadata>) -> Result<()> {
        let logic = |message: String| {
            Error::new(
                ErrorKind::Other(
                    "Symfony\\Component\\VarExporter\\Exception\\LogicException".to_owned(),
                ),
                message,
            )
        };
        let Some(parent) = parent else {
            return Ok(());
        };
        if !is_class(parent) {
            return Err(logic(format!(
                "Cannot generate lazy proxy: \"{}\" is not a class.",
                parent.name
            )));
        }
        if parent.is_final {
            return Err(logic(format!(
                "Cannot generate lazy proxy: class \"{}\" is final.",
                parent.name
            )));
        }
        if !parent.is_abstract && !self.extends_internal(parent) {
            return Err(logic(format!(
                "Cannot generate lazy proxy: leverage native lazy objects instead for class \"{}\".",
                parent.name
            )));
        }
        Ok(())
    }

    fn proxy_code(
        &self,
        class: String,
        parent: Option<&ClassMetadata>,
        interfaces: &[Arc<ClassMetadata>],
    ) -> ProxyCode {
        let mut ancestors: Vec<String> = Vec::new();
        let mut methods: Vec<String> = Vec::new();
        let mut add = |c: &ClassMetadata, ancestors: &mut Vec<String>| {
            if !ancestors.iter().any(|a| a.eq_ignore_ascii_case(&c.name)) {
                ancestors.push(c.name.clone());
            }
            for m in &c.methods {
                if !methods.iter().any(|n| n.eq_ignore_ascii_case(&m.name)) {
                    methods.push(m.name.clone());
                }
            }
        };
        let mut current = parent.map(|p| Arc::new(p.clone()));
        while let Some(c) = current {
            add(&c, &mut ancestors);
            current = c.parent.as_deref().and_then(|p| self.class(p));
        }
        let mut names: Vec<String> = parent.map_or_default(|p| self.classes.interface_names(p));
        for interface in interfaces {
            names.push(interface.name.clone());
            names.extend(self.classes.interface_names(interface));
        }
        for name in names {
            if let Some(interface) = self.class(&name) {
                add(&interface, &mut ancestors);
            }
        }
        ProxyCode {
            class,
            parent: parent.map(|p| p.name.clone()),
            interfaces: interfaces.iter().map(|i| i.name.clone()).collect(),
            ancestors,
            methods,
        }
    }

    /// `new \ReflectionClass($definition->getClass())`, `stdClass` for
    /// `object`.
    fn reflect(&self, definition: &Definition) -> Result<Arc<ClassMetadata>> {
        let defined = definition.class().unwrap_or_default();
        let name = if defined == "object" {
            "stdClass"
        } else {
            defined.as_str()
        };
        self.class(name).ok_or_else(|| {
            Error::new(
                ErrorKind::Other("ReflectionException".to_owned()),
                format!("Class \"{}\" does not exist", name.trim_start_matches('\\')),
            )
        })
    }

    /// The class-like named `name`; PHP's own `stdClass` is always there.
    fn class(&self, name: &str) -> Option<Arc<ClassMetadata>> {
        self.classes.class(name).or_else(|| {
            is_std_class(name).then(|| {
                let mut std_class = ClassMetadata::class("stdClass");
                std_class.is_internal = true;
                Arc::new(std_class)
            })
        })
    }

    /// Whether the class or one of its parents is internal.
    fn extends_internal(&self, class: &ClassMetadata) -> bool {
        let mut current = Some(Arc::new(class.clone()));
        while let Some(c) = current {
            if c.is_internal {
                return true;
            }
            current = c.parent.as_deref().and_then(|p| self.class(p));
        }
        false
    }

    /// Whether `newLazyGhost()` accepts the class.
    fn can_be_ghost(&self, class: &ClassMetadata) -> bool {
        class.kind == ClassKind::Class
            && !class.is_abstract
            && (is_std_class(&class.name) || !self.extends_internal(class))
    }
}

impl DumperInterface for LazyServiceDumper {
    fn is_proxy_candidate(
        &self,
        definition: &Definition,
        id: Option<&str>,
    ) -> Result<Option<ProxyKind>> {
        if definition.has_tag("proxy") {
            if !definition.is_lazy() {
                let shown =
                    id.map_or_else(|| definition.class().unwrap_or_default(), str::to_owned);
                return Err(Error::invalid_argument(format!(
                    "Invalid definition for service \"{shown}\": setting the \"proxy\" tag on a service requires it to be \"lazy\"."
                )));
            }
            return Ok(Some(ProxyKind::Proxy));
        }
        if !definition.is_lazy() {
            return Ok(None);
        }
        let Some(class) = definition
            .class()
            .filter(|class| !class.is_empty() && class != "0")
            .and_then(|class| self.class(&class))
            .filter(|class| is_class(class) || class.is_interface())
        else {
            return Ok(None);
        };
        if !matches!(definition.factory(), Value::Null) {
            return Ok(Some(ProxyKind::Proxy));
        }
        let returns_clone = definition.method_calls().values().any(|call| {
            call.as_array()
                .and_then(|call| call.get(&Key::Int(2)))
                .is_some_and(Value::is_truthy)
        });
        if returns_clone {
            return Ok(Some(ProxyKind::Proxy));
        }
        Ok(Some(if self.can_be_ghost(&class) {
            ProxyKind::Ghost
        } else {
            ProxyKind::Proxy
        }))
    }
}

/// `class_exists()`: a class or an enum, not an interface or a trait.
fn is_class(class: &ClassMetadata) -> bool {
    matches!(class.kind, ClassKind::Class | ClassKind::Enum)
}

/// `ReflectionClass::isAbstract()`: an interface counts, as its methods
/// are abstract.
fn is_abstract(class: &ClassMetadata) -> bool {
    class.is_abstract || class.is_interface()
}

fn is_std_class(name: &str) -> bool {
    name.trim_start_matches('\\')
        .eq_ignore_ascii_case("stdClass")
}
