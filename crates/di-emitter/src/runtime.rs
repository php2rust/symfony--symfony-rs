//! Writes the graph as a compiled container of the DI port's run-time
//! `Container`: the counterpart of `PhpDumper`'s container class, with
//! one factory function per service.
//!
//! Each function creates its service as `ContainerBuilder::createService()`
//! does, through the class registry's `ServiceCreator`: the definition's
//! deprecation, the arguments, the factory or the constructor, sharing
//! (before the method calls, or after the last wither), the properties,
//! the method calls with their conditionals, the configurator. A
//! reference to a shared service reads `$this->services` (or
//! `$this->privates`) first and calls the target's function otherwise, as
//! `PhpDumper` writes it.
//!
//! Where `ContainerBuilder::get()` creates nothing, the container does
//! what `PhpDumper`'s does: a parameter holding `%env()%` is a dynamic
//! parameter, a service closure a `Closure`, an iterator a
//! `RewindableGenerator`, a service locator an `Argument\ServiceLocator`
//! over `getService()`, a lazy service a lazy proxy. Closures, generators,
//! locators and proxies keep the container, as PHP's do
//! (`Container::downgrade()`).
//!
//! Upstream: none

use std::collections::HashSet;

use php2rs_compatibility_tools::value::{Key, Value};
use proc_macro2::{Ident, Literal, Span, TokenStream};
use quote::quote;
use symfony_dependency_injection::Container;

use crate::emit::{lit, value_tokens};
use crate::model::{
    ArgDef, CallDef, Definition, FactoryDef, Graph, OnInvalid, StrPart, constant_name,
};
use crate::scope::Analysis;
use crate::{Error, Location};

const CONTAINER_ID: &str = "service_container";
const TRACKED_FOR_RESET: &str = "container.tracked_for_reset";
const PROXY_TAG: &str = "proxy";
const SERVICE_LOCATOR_TAG: &str = "container.service_locator";
const SERVICE_LOCATOR_CLASS: &str =
    symfony_dependency_injection::service_locator::SERVICE_LOCATOR_CLASS;

/// What the compiled container needs that the graph does not say.
#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    /// The container's class name (`ProjectServiceContainer` by default,
    /// as `PhpDumper`'s `class` option).
    pub class: String,
    /// `getRemovedIds()`: the compiled builder's removed ids
    /// (`ContainerBuilder::get_removed_ids()`), private services included.
    pub removed_ids: Vec<String>,
    /// Whether lazy services are lazy proxies (the default). `false` is
    /// `PhpDumper` with `setProxyDumper(new NullDumper())`: a lazy service
    /// is created as any other, so a constructor cycle through it is
    /// refused.
    pub lazy_proxies: bool,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            class: "ProjectServiceContainer".to_owned(),
            removed_ids: Vec::new(),
            lazy_proxies: true,
        }
    }
}

/// The constructor arguments of a service: see [`Emitter::arguments`].
#[derive(Default)]
struct Arguments {
    creates: Vec<TokenStream>,
    setups: Vec<TokenStream>,
    values: Vec<TokenStream>,
}

struct Emitter<'a> {
    graph: &'a Graph,
    an: &'a Analysis,
    /// The function of each definition.
    function: Vec<Ident>,
    /// The `get{Camelized}Service` name of each definition.
    names: Vec<String>,
    /// The inline definitions set up after the service that gets them is
    /// shared: see [`Emitter::deferred_inlines`].
    deferred: HashSet<usize>,
}

/// The variable of a deferred inline definition.
fn inline_ident(i: usize) -> Ident {
    Ident::new(&format!("inline_{i}"), Span::call_site())
}

/// The inline definitions of an argument, those in its arrays too.
fn inlines(argument: &ArgDef) -> Vec<usize> {
    match argument {
        ArgDef::Inline(i) => vec![*i],
        ArgDef::Collection(items) => items.iter().flat_map(|(_, a)| inlines(a)).collect(),
        _ => Vec::new(),
    }
}

fn refuse(d: &Definition, message: impl Into<String>) -> Error {
    Error::new(d.origin.location(), message)
}

fn bytes(s: &str) -> TokenStream {
    let b = Literal::byte_string(s.as_bytes());
    quote! { &#b[..] }
}

/// A string holding `%env()%`: `$container->getEnv()`, concatenated
/// with the text around it.
fn env_tokens(parts: &[StrPart]) -> TokenStream {
    if let [StrPart::Env(name)] = parts {
        let name = lit(name);
        return quote! { c.get_env(#name)? };
    }
    let parts = parts.iter().map(|p| match p {
        StrPart::Text(t) => {
            let b = bytes(t);
            quote! { s.extend_from_slice(#b); }
        }
        StrPart::Env(name) => {
            // `PhpDumper` writes `getEnv('string:NAME')`.
            let name = lit(&format!("string:{name}"));
            quote! {
                s.extend_from_slice(
                    c.get_env(#name)?
                        .to_php_string_or_stringable()
                        .unwrap_or_default()
                        .as_bytes(),
                );
            }
        }
    });
    quote! {{
        let mut s: Vec<u8> = Vec::new();
        #(#parts)*
        Value::String(PhpString::from(s))
    }}
}

/// Code run later by a closure or a generator of the container: it
/// holds the container (`use ($container)`) and the creator, and
/// runs `body` with `c` and `rt` bound as in a factory function.
fn deferred(body: &TokenStream) -> TokenStream {
    quote! {
        let Some(c) = w.upgrade() else {
            return Err(container_gone());
        };
        let c: &Container = &c;
        let rt: &ServiceCreator = &rt;
        #body
    }
}

/// `['Closure', 'fromCallable'] === $definition->getFactory()`.
fn is_from_callable(d: &Definition) -> bool {
    matches!(&d.factory, Some(FactoryDef::Static { class, method }) if class == "Closure" && method == "fromCallable")
}

/// PHP's label pattern, `[a-zA-Z_\x7f-\xff][a-zA-Z0-9_\x7f-\xff]*`.
fn is_identifier(s: &str) -> bool {
    let mut bytes = s.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_' || b >= 0x7f)
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x7f)
}

/// `dumpLiteralClass()`'s check: labels separated by `\`, with an
/// optional leading `\`.
fn is_class_name(class: &str) -> bool {
    class
        .strip_prefix('\\')
        .unwrap_or(class)
        .split('\\')
        .all(is_identifier)
}

fn string_value(s: &str) -> TokenStream {
    let b = bytes(s);
    quote! { Value::String(PhpString::from(#b)) }
}

impl Emitter<'_> {
    /// The value of a reference to `id`, or `None` for a missing service
    /// (`null`, as `ContainerBuilder::get()` gives it).
    fn reference(&self, id: &str, on_invalid: OnInvalid) -> TokenStream {
        if id == CONTAINER_ID {
            return quote! { c.to_value() };
        }
        let Some(t) = self.an.resolve(id) else {
            return quote! { Value::Null };
        };
        let target = &self.graph.services[t];
        let tid = lit(&target.id);
        if target.id == CONTAINER_ID {
            return quote! { c.to_value() };
        }
        if target.synthetic {
            let behavior = match on_invalid {
                OnInvalid::Exception => quote! { InvalidBehavior::Exception },
                OnInvalid::Null => quote! { InvalidBehavior::Null },
                OnInvalid::Ignore => quote! { InvalidBehavior::Ignore },
                OnInvalid::IgnoreUninitialized => quote! { InvalidBehavior::IgnoreUninitialized },
            };
            return quote! { c.get(#tid, #behavior)?.unwrap_or_default() };
        }
        let registry = if target.public {
            quote! { shared_service }
        } else {
            quote! { private_service }
        };
        if on_invalid == OnInvalid::IgnoreUninitialized {
            return if target.shared {
                quote! { c.#registry(#tid).unwrap_or_default() }
            } else {
                quote! { Value::Null }
            };
        }
        let f = &self.function[t];
        if target.shared {
            quote! {
                match c.#registry(#tid) {
                    Some(service) => service,
                    None => #f(c, rt)?,
                }
            }
        } else {
            quote! { #f(c, rt)? }
        }
    }

    /// The array of `items`, each of the value that `value` gives.
    fn collection(
        items: &[(Option<Key>, ArgDef)],
        value: impl Fn(&ArgDef) -> Result<TokenStream, Error>,
    ) -> Result<TokenStream, Error> {
        let mut inserts = Vec::new();
        for (key, item) in items {
            let value = value(item)?;
            inserts.push(match key {
                None => quote! { let _ = a.push(#value); },
                Some(Key::Int(i)) => quote! { a.insert(Key::Int(#i), #value); },
                Some(Key::Str(s)) => {
                    let b = Literal::byte_string(s.as_bytes());
                    quote! { a.insert(Key::Str(PhpString::from(&#b[..])), #value); }
                }
            });
        }
        Ok(quote! {{
            let mut a = PhpArray::new();
            #(#inserts)*
            Value::Array(a)
        }})
    }

    /// Whether the lazy definition refers to itself in the arguments of
    /// its own constructor and is not shared, so that the container
    /// cannot give it its proxy (`$lazyLoad`, a ghost in upstream).
    fn is_own_ghost(&self, d: &Definition) -> bool {
        d.lazy
            && !d.shared
            && !d.inline
            && d.factory.is_none()
            && d.arguments.iter().any(|a| self.refers_to(a, d))
    }

    /// Whether the argument is a direct reference to `d`, or an array
    /// with one.
    fn refers_to(&self, argument: &ArgDef, d: &Definition) -> bool {
        match argument {
            ArgDef::Ref { id, .. } => self
                .an
                .resolve(id)
                .is_some_and(|t| self.graph.services[t].id == d.id),
            ArgDef::Collection(items) => items.iter().any(|(_, item)| self.refers_to(item, d)),
            _ => false,
        }
    }

    /// A constructor argument of a definition of [`Self::is_own_ghost`]:
    /// a direct reference to the service is its proxy, `this`.
    fn own_argument(&self, argument: &ArgDef, d: &Definition) -> Result<TokenStream, Error> {
        match argument {
            ArgDef::Ref { .. } if self.refers_to(argument, d) => Ok(quote! { this.clone() }),
            ArgDef::Collection(items) => Self::collection(items, |item| self.own_argument(item, d)),
            other => self.argument(other, d),
        }
    }

    fn argument(&self, arg: &ArgDef, d: &Definition) -> Result<TokenStream, Error> {
        Ok(match arg {
            ArgDef::Value(v) => value_tokens(v).map_err(|e| refuse(d, e.message))?,
            ArgDef::Env(parts) => env_tokens(parts),
            ArgDef::Collection(items) => Self::collection(items, |item| self.argument(item, d))?,
            ArgDef::Ref { id, on_invalid, .. } => self.reference(id, *on_invalid),
            // Created by `arguments()`, before the service that gets it.
            ArgDef::Inline(i) if self.deferred.contains(i) => {
                let name = inline_ident(*i);
                quote! { #name.clone() }
            }
            ArgDef::Inline(i) => {
                let f = &self.function[*i];
                quote! { #f(c, rt)? }
            }
            ArgDef::Closure { id, on_invalid, .. } => {
                // fn () => $container->services['id'] ?? ...
                let body = deferred(&{
                    let reference = self.reference(id, *on_invalid);
                    quote! { Ok(#reference) }
                });
                quote! {{
                    let w = c.downgrade();
                    let rt = rt.clone();
                    Closure::object(move |_| { #body })
                }}
            }
            ArgDef::Iterator(items) => self.iterator(items, d)?,
            ArgDef::Locator { items, .. } => self.locator_argument(items, d)?,
            ArgDef::EnvClosure {
                value,
                default,
                stringable,
                ..
            } => {
                // new EnvClosure(fn () => value, default): the object when
                // stringable, else a closure that calls it.
                let body = deferred(&{
                    let value = self.argument(value, d)?;
                    quote! { Ok(#value) }
                });
                let default = value_tokens(default).map_err(|e| refuse(d, e.message))?;
                let object = if *stringable {
                    quote! { Value::new_object(env_closure) }
                } else {
                    quote! { Closure::object(move |_| env_closure.invoke()) }
                };
                quote! {{
                    let w = c.downgrade();
                    let rt = rt.clone();
                    let env_closure = EnvClosure::new(move || { #body }, #default);
                    #object
                }}
            }
            ArgDef::Expression { expression, .. } => {
                let expression = lit(expression);
                quote! { c.evaluate_expression(#expression, None)? }
            }
            ArgDef::Constant(name) => {
                let name = lit(name);
                quote! { rt.constant(#name)? }
            }
        })
    }

    /// `new RewindableGenerator(function () use ($container) { yield
    /// ... }, $count)`: references to missing services are left out,
    /// `on-invalid="ignore_uninitialized"` ones are yielded (and counted)
    /// only when the service is initialized.
    fn iterator(
        &self,
        items: &[(Option<Key>, ArgDef)],
        d: &Definition,
    ) -> Result<TokenStream, Error> {
        let mut arms = Vec::new();
        let mut counted = Vec::new();
        let mut known = 0_i64;
        for (position, (key, item)) in items.iter().enumerate() {
            let key = match key {
                Some(Key::Str(s)) => {
                    let b = Literal::byte_string(s.as_bytes());
                    quote! { Value::String(PhpString::from(&#b[..])) }
                }
                Some(Key::Int(i)) => quote! { Value::Int(#i) },
                None => {
                    let i = i64::try_from(position).unwrap_or(i64::MAX);
                    quote! { Value::Int(#i) }
                }
            };
            let condition = match item {
                ArgDef::Ref { id, on_invalid, .. } if id != CONTAINER_ID => {
                    if self.an.resolve(id).is_none() {
                        continue;
                    }
                    if *on_invalid == OnInvalid::IgnoreUninitialized {
                        let value = self.reference(id, OnInvalid::IgnoreUninitialized);
                        Some(quote! { !(#value).is_null() })
                    } else {
                        None
                    }
                }
                _ => None,
            };
            let value = self.argument(item, d)?;
            let i = arms.len();
            let yielded = quote! { Some(Ok((#key, #value))) };
            arms.push(if let Some(condition) = &condition {
                quote! { #i => if #condition { #yielded } else { None } }
            } else {
                quote! { #i => #yielded }
            });
            match condition {
                Some(condition) => counted.push(condition),
                None => known += 1,
            }
        }
        let n = arms.len();
        let step = deferred(&quote! {
            match i {
                #(#arms,)*
                _ => None,
            }
        });
        let generator = quote! {
            let w = c.downgrade();
            let rt = rt.clone();
            move || -> Generator {
                let w = w.clone();
                let rt = rt.clone();
                Box::new((0..#n).filter_map(move |i| {
                    let item = (|| -> Result<Option<Result<(Value, Value)>>> { Ok({ #step }) })();
                    item.unwrap_or_else(|e| Some(Err(e)))
                }))
            }
        };
        Ok(if counted.is_empty() {
            quote! {{ RewindableGenerator::new({ #generator }, #known).into_value() }}
        } else {
            let count = deferred(&quote! {
                let mut n: i64 = #known;
                #(if #counted { n += 1; })*
                Ok(n)
            });
            quote! {{
                let generator = { #generator };
                let w = c.downgrade();
                let rt = rt.clone();
                RewindableGenerator::with_count_callback(generator, move || { #count }).into_value()
            }}
        })
    }

    /// `addNewInstance()` of a `ServiceLocator` tagged
    /// `container.service_locator`: `new Argument\ServiceLocator(
    /// $container->getService(...), $serviceMap, $serviceTypes)`, its map
    /// holding `[registry, id, method, load]` for each reference of the
    /// first argument's service closures, or `None` for another
    /// definition.
    fn locator(&self, d: &Definition) -> Result<Option<TokenStream>, Error> {
        if !d.tags.iter().any(|t| t == SERVICE_LOCATOR_TAG)
            || self.class_name(&d.class, d)? != SERVICE_LOCATOR_CLASS
        {
            return Ok(None);
        }
        let items: &[(Option<Key>, ArgDef)] = match d.arguments.first() {
            Some(ArgDef::Collection(items)) => items,
            _ => &[],
        };
        let mut map = Vec::new();
        for (position, (key, item)) in items.iter().enumerate() {
            let key = match key {
                Some(Key::Str(s)) => s.to_string_lossy().into_owned(),
                Some(Key::Int(i)) => i.to_string(),
                None => position.to_string(),
            };
            let key = lit(&key);
            let ArgDef::Closure { id, on_invalid, .. } = item else {
                // `$argument->getValues()[0]` of something else than a
                // service closure: an error in PHP.
                return Err(refuse(
                    d,
                    "a service locator's first argument must hold service closures",
                ));
            };
            let entry = self.service_entry(d, id, *on_invalid)?;
            map.push(quote! { (#key.to_owned(), #entry) });
        }
        Ok(Some(Self::argument_locator(&map)))
    }

    /// `new Argument\ServiceLocator($container->getService(...), $map)`.
    fn argument_locator(map: &[TokenStream]) -> TokenStream {
        let body = deferred(&quote! { get_service(c, rt, arguments) });
        quote! {{
            let w = c.downgrade();
            let rt = rt.clone();
            let factory: ArgumentFactory = Arc::new(move |arguments: &[Value]| { #body });
            ServiceLocator::argument(factory, vec![#(#map),*], None).into_value()
        }}
    }

    /// The service map entry of a reference: `[$registry, $id, $method,
    /// $load]` (`$method` null for an `ignore_uninitialized` one).
    fn service_entry(
        &self,
        d: &Definition,
        id: &str,
        on_invalid: OnInvalid,
    ) -> Result<TokenStream, Error> {
        Ok(if id == CONTAINER_ID {
            let id = string_value(id);
            quote! { vec![Value::String(PhpString::from("services")), #id, Value::Null, Value::Bool(false)] }
        } else {
            // $this->container->getDefinition($id), aliases resolved.
            let Some(t) = self.an.resolve(id) else {
                return Err(refuse(
                    d,
                    format!("You have requested a non-existent service \"{id}\"."),
                ));
            };
            let target = &self.graph.services[t];
            let registry = match (target.shared, target.public) {
                (true, true) => quote! { Value::String(PhpString::from("services")) },
                (true, false) => quote! { Value::String(PhpString::from("privates")) },
                (false, _) => quote! { Value::Bool(false) },
            };
            let tid = string_value(&target.id);
            let method = if on_invalid == OnInvalid::IgnoreUninitialized {
                quote! { Value::Null }
            } else {
                string_value(&self.names[t])
            };
            quote! { vec![#registry, #tid, #method, Value::Bool(false)] }
        })
    }

    /// A `ServiceLocatorArgument` that no tag turned into a service: its
    /// references in the service map, other values as `[$value]`.
    fn locator_argument(
        &self,
        items: &[(Option<Key>, ArgDef)],
        d: &Definition,
    ) -> Result<TokenStream, Error> {
        let mut map = Vec::new();
        for (position, (key, item)) in items.iter().enumerate() {
            let key = match key {
                Some(Key::Str(s)) => s.to_string_lossy().into_owned(),
                Some(Key::Int(i)) => i.to_string(),
                None => position.to_string(),
            };
            let key = lit(&key);
            let entry = match item {
                ArgDef::Ref { id, on_invalid, .. } => self.service_entry(d, id, *on_invalid)?,
                other => {
                    let value = self.argument(other, d)?;
                    quote! { vec![#value] }
                }
            };
            map.push(quote! { (#key.to_owned(), #entry) });
        }
        Ok(Self::argument_locator(&map))
    }

    /// A class name from the definition, with its `%name%` parameters
    /// resolved (`$parameterBag->resolveValue($class)`).
    fn class_name(&self, class: &str, d: &Definition) -> Result<String, Error> {
        let parameters = self
            .graph
            .parameters
            .iter()
            .map(|(k, v)| (k.clone(), crate::model::escape(v)))
            .collect();
        match crate::model::string_arg(class, &parameters).map_err(|m| refuse(d, m))? {
            ArgDef::Value(Value::String(s)) => Ok(s.to_string_lossy().into_owned()),
            _ => Err(refuse(
                d,
                format!("the class \"{class}\" is not a string known at build time"),
            )),
        }
    }

    /// The callable of a factory or configurator, as a value.
    fn callable(&self, f: &FactoryDef, d: &Definition) -> Result<TokenStream, Error> {
        Ok(match f {
            FactoryDef::Function(name) => string_value(name),
            FactoryDef::Static { class, method } => {
                let class = string_value(&self.class_name(class, d)?);
                let method = string_value(method);
                quote! { Value::Array(PhpArray::list([#class, #method])) }
            }
            FactoryDef::Service { service, method } => {
                let service = self.argument(service, d)?;
                let method = string_value(method);
                quote! { Value::Array(PhpArray::list([#service, #method])) }
            }
        })
    }

    fn factory(&self, f: &FactoryDef, d: &Definition) -> Result<TokenStream, Error> {
        if let FactoryDef::Static { method, .. } | FactoryDef::Service { method, .. } = f
            && !is_identifier(method)
        {
            return Err(refuse(
                d,
                format!(
                    "Cannot dump definition because of invalid factory method ({}).",
                    if method.is_empty() { "n/a" } else { method }
                ),
            ));
        }
        Ok(match f {
            FactoryDef::Function(name) => {
                let name = lit(name);
                quote! { Factory::Function(#name.to_owned()) }
            }
            FactoryDef::Static { class, method } => {
                let class = self.class_name(class, d)?;
                if class.is_empty() {
                    return Err(refuse(
                        d,
                        format!(
                            "Cannot dump definition: \"{}\" service is defined to be created by a factory but is missing the service reference, did you forget to define the factory service id or class?",
                            if d.inline {
                                "inline".to_owned()
                            } else {
                                format!("The \"{}\"", d.id)
                            }
                        ),
                    ));
                }
                if !is_class_name(&class) {
                    return Err(refuse(
                        d,
                        format!(
                            "Cannot dump definition because of invalid class name ('{}').",
                            class.replace('\\', "\\\\")
                        ),
                    ));
                }
                let class = string_value(&class);
                let method = lit(method);
                quote! { Factory::Method(#class, #method.to_owned()) }
            }
            FactoryDef::Service { service, method } => {
                let service = self.argument(service, d)?;
                let method = lit(method);
                quote! { Factory::Method(#service, #method.to_owned()) }
            }
        })
    }

    /// `getServiceConditionals()` known at build time: a call is skipped
    /// when an `on-invalid="ignore"` reference of its arguments names a
    /// missing service.
    fn skips_call(&self, arguments: &[ArgDef]) -> bool {
        arguments.iter().any(|a| match a {
            ArgDef::Ref {
                id,
                on_invalid: OnInvalid::Ignore,
                ..
            } => id != CONTAINER_ID && self.an.resolve(id).is_none(),
            ArgDef::Collection(items) => {
                self.skips_call(&items.iter().map(|(_, a)| a.clone()).collect::<Vec<_>>())
            }
            _ => false,
        })
    }

    /// `getInitializedConditionals()`: the ids that must be initialized
    /// for a call to run.
    fn initialized_conditionals(arguments: &[ArgDef], out: &mut Vec<String>) {
        for a in arguments {
            match a {
                ArgDef::Ref {
                    id,
                    on_invalid: OnInvalid::IgnoreUninitialized,
                    ..
                } => {
                    if !out.contains(id) {
                        out.push(id.clone());
                    }
                }
                ArgDef::Collection(items) => {
                    let inner: Vec<ArgDef> = items.iter().map(|(_, a)| a.clone()).collect();
                    Self::initialized_conditionals(&inner, out);
                }
                _ => {}
            }
        }
    }

    fn call(&self, call: &CallDef, d: &Definition) -> Result<TokenStream, Error> {
        if self.skips_call(&call.arguments) {
            return Ok(TokenStream::new());
        }
        let mut conditionals = Vec::new();
        Self::initialized_conditionals(&call.arguments, &mut conditionals);
        let checks = conditionals.iter().map(|id| {
            let value = self.reference(id, OnInvalid::IgnoreUninitialized);
            quote! { (#value).is_truthy() }
        });
        let arguments = call
            .arguments
            .iter()
            .map(|a| self.argument(a, d))
            .collect::<Result<Vec<_>, Error>>()?;
        let method = lit(&call.method);
        let invoke = if call.returns_clone {
            quote! { instance = call_method(&instance, #method, &[#(#arguments),*])?; }
        } else {
            quote! { call_method(&instance, #method, &[#(#arguments),*])?; }
        };
        Ok(if conditionals.is_empty() {
            invoke
        } else {
            quote! { if true #(&& #checks)* { #invoke } }
        })
    }

    /// The body of the function of a lazy definition `i`: its proxy
    /// (`$container->createProxy()`), shared as the service; the real
    /// instance is created by `real` on first use.
    fn lazy_body(&self, i: usize, real: &Ident) -> Result<TokenStream, Error> {
        let d = &self.graph.services[i];
        if d.tags.iter().any(|t| t == PROXY_TAG) && d.proxy_interfaces.is_empty() {
            return Err(refuse(
                d,
                format!(
                    "the lazy service \"{}\" tagged \"{PROXY_TAG}\" without an interface is not created by a compiled container yet",
                    d.id
                ),
            ));
        }
        let shown = if d.inline { "" } else { d.id.as_str() };
        let id = lit(shown);
        let proxied = lit(if d.inline { d.class.as_str() } else { shown });
        let class = lit(&self.class_name(&d.class, d)?);
        let deprecation = self.deprecation(d, shown);
        let (registry, store_fn) = Self::registry(d);
        let named_shared = !d.inline && d.shared;
        let already = named_shared.then(|| {
            quote! {
                if let Some(service) = c.#registry(#id) {
                    return Ok(service);
                }
            }
        });
        let store = named_shared.then(|| quote! { c.#store_fn(#id, instance.clone()); });
        let own_ghost = self.is_own_ghost(d);
        let (this, parameter) = if own_ghost {
            (Some(quote! { , this }), Some(quote! { this: &Value }))
        } else {
            (None, None)
        };
        let create = deferred(&quote! { #real(c, rt #this) });
        let initializer = quote! {
            move |#parameter| {
                let rt = &rt2;
                #create
            }
        };
        let given = if own_ghost {
            quote! { initializer }
        } else {
            initializer.clone()
        };
        let proxy = if d.proxy_interfaces.is_empty() {
            quote! { rt.lazy_proxy(#proxied, #class, #given) }
        } else {
            let interfaces = d.proxy_interfaces.iter().map(|i| lit(i));
            quote! { rt.lazy_interface_proxy(#proxied, #class, &[#(#interfaces),*], #given) }
        };
        let proxy = if own_ghost {
            quote! { self_referencing(|initializer| #proxy, #initializer)? }
        } else {
            quote! { #proxy? }
        };
        Ok(quote! {
            #deprecation
            #already
            let instance = {
                let w = c.downgrade();
                let rt2 = rt.clone();
                #proxy
            };
            #store
            Ok(instance)
        })
    }

    /// Whether `createService()` makes the definition with
    /// `LazyClosure::getCode()`: a `Closure::fromCallable()` factory, lazy
    /// or of an interface (an adapter), of a callable `[$target,
    /// $method]` or of a service.
    fn is_lazy_closure(&self, d: &Definition) -> Result<bool, Error> {
        if !is_from_callable(d) {
            return Ok(false);
        }
        let array_callable = match d.arguments.first() {
            Some(ArgDef::Ref { .. } | ArgDef::Inline(_)) => true,
            Some(ArgDef::Collection(items)) => items.len() == 2,
            _ => false,
        };
        Ok(d.lazy || (array_callable && !matches!(self.closure_class(d)?.as_str(), "Closure")))
    }

    /// The class of a `Closure::fromCallable()` definition: `Closure`
    /// when it has none.
    fn closure_class(&self, d: &Definition) -> Result<String, Error> {
        if d.class.is_empty() {
            return Ok("Closure".to_owned());
        }
        self.class_name(&d.class, d)
    }

    /// The body of the function of a `Closure::fromCallable()` service
    /// that is lazy or an adapter: `eval(LazyClosure::getCode($initializer, $callable,
    /// $class, $container, $id))` as `PhpDumper` writes it, the
    /// initializer resolving the callable's target on the first call.
    fn lazy_closure_body(&self, d: &Definition) -> Result<TokenStream, Error> {
        let invalid = || {
            refuse(
                d,
                format!(
                    "the lazy closure service \"{}\" needs a callable [service, method]",
                    d.id
                ),
            )
        };
        let (target, method) = match d.arguments.first() {
            Some(target @ (ArgDef::Ref { .. } | ArgDef::Inline(_))) => {
                (target.clone(), "__invoke".to_owned())
            }
            Some(ArgDef::Collection(items)) if items.len() == 2 => {
                let item = |i: i64| {
                    items
                        .iter()
                        .enumerate()
                        .find(|(n, (key, _))| match key {
                            Some(Key::Int(k)) => *k == i,
                            None => i64::try_from(*n).is_ok_and(|n| n == i),
                            Some(Key::Str(_)) => false,
                        })
                        .map(|(_, (_, arg))| arg)
                };
                let target = item(0).ok_or_else(invalid)?;
                let Some(ArgDef::Value(Value::String(method))) = item(1) else {
                    return Err(invalid());
                };
                if !matches!(target, ArgDef::Ref { .. } | ArgDef::Inline(_)) {
                    return Err(invalid());
                }
                (target.clone(), method.to_string_lossy().into_owned())
            }
            _ => return Err(invalid()),
        };
        let target_class = match &target {
            ArgDef::Ref { id, .. } => self.an.resolve(id).map(|t| &self.graph.services[t]),
            ArgDef::Inline(i) => Some(&self.graph.services[*i]),
            _ => None,
        }
        .map(|t| self.class_name(&t.class, t))
        .transpose()?;
        let target_class = if let Some(class) = target_class {
            let class = lit(&class);
            quote! { Some(#class) }
        } else {
            quote! { None }
        };
        let shown = if d.inline { "" } else { d.id.as_str() };
        let id = lit(shown);
        let for_id = if d.inline {
            quote! { None }
        } else {
            quote! { Some(#id) }
        };
        let class = lit(&self.closure_class(d)?);
        let method = lit(&method);
        let resolve = deferred(&{
            let value = self.argument(&target, d)?;
            quote! { Ok(#value) }
        });
        let deprecation = self.deprecation(d, shown);
        let (registry, store_fn) = Self::registry(d);
        let named_shared = !d.inline && d.shared;
        let already = named_shared.then(|| {
            quote! {
                if let Some(service) = c.#registry(#id) {
                    return Ok(service);
                }
            }
        });
        let store = named_shared.then(|| quote! { c.#store_fn(#id, instance.clone()); });
        Ok(quote! {
            #deprecation
            #already
            let instance = {
                let w = c.downgrade();
                let rt2 = rt.clone();
                rt.lazy_closure_code(#class, #target_class, #method, #for_id, move || {
                    let rt = rt2.clone();
                    #resolve
                })?
            };
            #store
            Ok(instance)
        })
    }

    /// `trigger_deprecation()` of a deprecated definition.
    fn deprecation(&self, d: &Definition, shown: &str) -> Option<TokenStream> {
        let _ = self;
        d.deprecation.as_ref().map(|dep| {
            let package = bytes(&dep.package);
            let version = bytes(&dep.version);
            let message = bytes(&dep.message.replace("%service_id%", shown));
            quote! { trigger_deprecation(#package, #version, #message); }
        })
    }

    /// The registry of a definition and the function storing into it.
    fn registry(d: &Definition) -> (TokenStream, TokenStream) {
        if d.public {
            (quote! { shared_service }, quote! { store_service })
        } else {
            (quote! { private_service }, quote! { store_private })
        }
    }

    /// The function removing a definition from its registry.
    fn unset(d: &Definition) -> TokenStream {
        if d.public {
            quote! { unset_service }
        } else {
            quote! { unset_private }
        }
    }

    /// `$configurator($instance)`, checked to be callable.
    fn configurator(&self, d: &Definition) -> Result<TokenStream, Error> {
        Ok(match &d.configurator {
            Some(f) => {
                let callable = self.callable(f, d)?;
                quote! {
                    let configurator = #callable;
                    if !rt.is_callable(&configurator) {
                        return Err(Error::invalid_argument(format!(
                            "The configure callable for class \"{}\" is not a callable.",
                            instance.debug_type()
                        )));
                    }
                    rt.call_callable(&configurator, &PhpArray::list([instance.clone()]))?;
                }
            }
            None => TokenStream::new(),
        })
    }

    /// The new instance: a service locator, an `@=` factory's
    /// expression, a factory call or a constructor call.
    fn create(&self, d: &Definition, id: &Literal, deprecated: bool) -> Result<TokenStream, Error> {
        Ok(if let Some(locator) = self.locator(d)? {
            locator
        } else if let Some(FactoryDef::Function(name)) = &d.factory
            && let Some(expression) = name.strip_prefix("@=")
        {
            // `(($args = new ServiceLocator(...)) ? (<expression>) : null)`
            let expression = lit(expression);
            quote! {
                c.evaluate_expression(
                    #expression,
                    Some(arguments.iter().map(|(_, v)| v.clone()).collect()),
                )?
            }
        } else if let Some(f) = &d.factory {
            let factory = self.factory(f, d)?;
            quote! { rt.create_with_factory(#id, &#factory, &arguments, #deprecated)? }
        } else {
            let class = self.instance_class(d)?;
            quote! { rt.create_instance(#id, #class, &arguments, #deprecated)? }
        })
    }

    /// The class of `new $class(...)`: known at build time, or a string
    /// of env vars (`'%env(FOO)%'`) read from the container when the
    /// service is created, as `PhpDumper`'s `new ($container->getEnv('FOO'))`.
    fn instance_class(&self, d: &Definition) -> Result<TokenStream, Error> {
        let parameters = self
            .graph
            .parameters
            .iter()
            .map(|(k, v)| (k.clone(), crate::model::escape(v)))
            .collect();
        if let ArgDef::Env(parts) =
            crate::model::string_arg(&d.class, &parameters).map_err(|m| refuse(d, m))?
        {
            let value = env_tokens(&parts);
            return Ok(quote! {
                &(#value)
                    .to_php_string_or_stringable()
                    .unwrap_or_default()
                    .to_string_lossy()
            });
        }
        let class = lit(&self.class_name(&d.class, d)?);
        Ok(quote! { #class })
    }

    /// The properties, method calls and configurator of an inline
    /// definition without withers, run on `instance`.
    fn setup(&self, d: &Definition) -> Result<TokenStream, Error> {
        self.setup_with_store(d, None, None)
    }

    /// The inline constructor arguments of service `i` (also those in an
    /// array) that are set up after `i` is shared: of `new Class(...)` (not of a factory) of a
    /// shared, not lazy service without withers, whose setup gets `i`
    /// again ([`Self::defers_setup`]), as `PhpDumper`'s dumps of
    /// `container_almost_circular.php` do. They have no function of
    /// their own.
    fn deferred_inlines(&self, i: usize) -> Vec<usize> {
        let d = &self.graph.services[i];
        if d.inline
            || !d.shared
            || d.lazy
            || d.factory.is_some()
            || d.calls.iter().any(|c| c.returns_clone)
        {
            return Vec::new();
        }
        d.arguments
            .iter()
            .flat_map(inlines)
            .filter(|j| self.defers_setup(*j, i))
            .collect()
    }

    /// Whether inline definition `j`, a constructor argument of service
    /// `owner`, is set up after `owner` is shared: it has a setup, no
    /// wither, and its setup can get `owner` again (through closures and
    /// iterators too; not through a lazy service), as in `PhpDumper`'s dumps
    /// of `container_almost_circular.php`.
    fn defers_setup(&self, j: usize, owner: usize) -> bool {
        let inline = &self.graph.services[j];
        if inline.lazy
            || !inline.errors.is_empty()
            || inline.calls.iter().any(|c| c.returns_clone)
            || (inline.calls.is_empty()
                && inline.properties.is_empty()
                && inline.configurator.is_none())
        {
            return false;
        }
        let mut pending: Vec<&ArgDef> = inline
            .properties
            .iter()
            .map(|(_, a)| a)
            .chain(inline.calls.iter().flat_map(|c| c.arguments.iter()))
            .collect();
        if let Some(FactoryDef::Service { service, .. }) = &inline.configurator {
            pending.push(service);
        }
        let mut seen = HashSet::new();
        while let Some(a) = pending.pop() {
            let target = match a {
                ArgDef::Ref { id, .. } | ArgDef::Closure { id, .. } => self.an.resolve(id),
                ArgDef::Inline(k) => Some(*k),
                ArgDef::Collection(items)
                | ArgDef::Iterator(items)
                | ArgDef::Locator { items, .. } => {
                    pending.extend(items.iter().map(|(_, a)| a));
                    None
                }
                _ => None,
            };
            let Some(k) = target else {
                continue;
            };
            if k == owner {
                return true;
            }
            let service = &self.graph.services[k];
            if service.lazy || !seen.insert(k) {
                continue;
            }
            pending.extend(service.arguments.iter());
            pending.extend(service.properties.iter().map(|(_, a)| a));
            pending.extend(service.calls.iter().flat_map(|c| c.arguments.iter()));
            if let Some(FactoryDef::Service { service, .. }) = &service.factory {
                pending.push(service);
            }
            if let Some(FactoryDef::Service { service, .. }) = &service.configurator {
                pending.push(service);
            }
        }
        false
    }

    /// The constructor arguments of service `i`. Deferred inline ones
    /// ([`Self::deferred_inlines`]) are created first (`creates`) and set
    /// up once the service is shared (`setups`).
    fn arguments(&self, i: usize) -> Result<Arguments, Error> {
        let d = &self.graph.services[i];
        let mut out = Arguments::default();
        for j in self.deferred_inlines(i) {
            let inline = &self.graph.services[j];
            let name = inline_ident(j);
            let inline_arguments = inline
                .arguments
                .iter()
                .map(|a| self.argument(a, inline))
                .collect::<Result<Vec<_>, Error>>()?;
            let inline_create = self.create(inline, &lit(""), inline.deprecation.is_some())?;
            let inline_deprecation = self.deprecation(inline, "");
            out.creates.push(quote! {
                let #name = {
                    #inline_deprecation
                    let arguments = PhpArray::list([#(#inline_arguments),*]);
                    #inline_create
                };
            });
            let inline_setup = self.setup(inline)?;
            out.setups.push(quote! {
                {
                    let instance = #name;
                    #inline_setup
                }
            });
        }
        out.values = d
            .arguments
            .iter()
            .map(|a| {
                if self.is_own_ghost(d) {
                    self.own_argument(a, d)
                } else {
                    self.argument(a, d)
                }
            })
            .collect::<Result<_, Error>>()?;
        Ok(out)
    }

    /// The properties, calls and configurator of `d`, with `store` (the
    /// sharing of the service) after its last wither call.
    fn setup_with_store(
        &self,
        d: &Definition,
        last_wither: Option<usize>,
        store: Option<&TokenStream>,
    ) -> Result<TokenStream, Error> {
        let mut properties = Vec::new();
        for (name, a) in &d.properties {
            let value = self.argument(a, d)?;
            let name = lit(name);
            properties.push(quote! { rt.set_property(&instance, #name, #value)?; });
        }
        let mut calls = Vec::new();
        for (k, call) in d.calls.iter().enumerate() {
            calls.push(self.call(call, d)?);
            if last_wither == Some(k) {
                calls.push(store.cloned().unwrap_or_default());
            }
        }
        let configurator = self.configurator(d)?;
        Ok(quote! {
            #(#properties)*
            #(#calls)*
            #configurator
        })
    }

    /// The body of the function creating definition `i`; for a lazy
    /// definition, of the one creating its real instance, which the
    /// proxy already shares.
    fn body(&self, i: usize) -> Result<TokenStream, Error> {
        let d = &self.graph.services[i];
        // `throw new RuntimeException(reset($e))` of an errored definition.
        if let Some(error) = d.errors.first() {
            let error = lit(error);
            return Ok(quote! { Err(Error::runtime(#error)) });
        }
        if d.tags.iter().any(|t| t == TRACKED_FOR_RESET) {
            return Err(refuse(
                d,
                format!(
                    "the service \"{}\" tagged \"{TRACKED_FOR_RESET}\" is not created by a compiled container yet",
                    d.id
                ),
            ));
        }
        let shown = if d.inline { "" } else { d.id.as_str() };
        let id = lit(shown);
        let deprecated = d.deprecation.is_some();
        let deprecation = self.deprecation(d, shown);

        let (registry, store_fn) = Self::registry(d);
        let named_shared = !d.inline && d.shared && !d.lazy;
        let Arguments {
            creates: deferred_creates,
            setups: deferred_setups,
            values: arguments,
        } = self.arguments(i)?;

        let already = named_shared.then(|| {
            quote! {
                if let Some(service) = c.#registry(#id) {
                    return Ok(service);
                }
            }
        });
        let store = named_shared.then(|| quote! { c.#store_fn(#id, instance.clone()); });

        let create = self.create(d, &id, deprecated)?;

        let last_wither = d.calls.iter().rposition(|c| c.returns_clone);
        let share_first = if last_wither.is_none() {
            store.clone()
        } else {
            None
        };
        // `if (isset($container->services['id'])) { return ...; }` after
        // the new instance: a factory (or constructor) that got the
        // service again through a locator or a closure shared it first.
        let reentered = (named_shared && last_wither.is_none()).then(|| {
            quote! {
                if let Some(service) = c.#registry(#id) {
                    return Ok(service);
                }
            }
        });

        let setup = self.setup_with_store(d, last_wither, store.as_ref())?;
        let mutable = if last_wither.is_some() {
            quote! { mut }
        } else {
            TokenStream::new()
        };
        if !named_shared || setup.is_empty() {
            return Ok(quote! {
                #deprecation
                #(#deferred_creates)*
                let arguments = PhpArray::list([#(#arguments),*]);
                #already
                let #mutable instance = #create;
                #reentered
                #share_first
                #(#deferred_setups)*
                #setup
                Ok(instance)
            });
        }
        // The service is shared before its setup (or after its last
        // wither): a failing setup evicts it, as PhpDumper's
        // `try { ... } catch (\Throwable $e) { unset(...); throw $e; }`.
        let unset = Self::unset(d);
        Ok(quote! {
            #deprecation
            #(#deferred_creates)*
            let arguments = PhpArray::list([#(#arguments),*]);
            #already
            let instance = #create;
            #reentered
            #share_first
            let setup = move || -> Result<Value> {
                #(#deferred_setups)*
                let #mutable instance = instance;
                #setup
                Ok(instance)
            };
            setup().inspect_err(|_| c.#unset(#id))
        })
    }
}

/// A compiled parameter's text (unescaped, its env placeholders written
/// `%env(NAME)%`) as text and env parts.
fn env_parts(text: &str) -> Vec<StrPart> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("%env(") {
        let after = &rest[start + 5..];
        let Some(end) = after.find(")%") else {
            break;
        };
        if start > 0 {
            parts.push(StrPart::Text(rest[..start].to_owned()));
        }
        parts.push(StrPart::Env(after[..end].to_owned()));
        rest = &after[end + 2..];
    }
    if !rest.is_empty() {
        parts.push(StrPart::Text(rest.to_owned()));
    }
    parts
}

/// Whether an array parameter holds an `%env()%` string.
fn holds_env(value: &Value) -> bool {
    match value {
        Value::String(s) => s.as_bytes().windows(5).any(|w| w == b"%env("),
        Value::Array(a) => a.values().any(holds_env),
        _ => false,
    }
}

/// Whether a parameter holds an enum case.
fn holds_constant(value: &Value) -> bool {
    match value {
        Value::Array(a) => a.values().any(holds_constant),
        _ => constant_name(value).is_some(),
    }
}

/// A parameter value that holds enum cases, each taken from the class
/// registry (`rt.constant()`).
fn constant_tokens(value: &Value) -> Result<TokenStream, Error> {
    if let Some(name) = constant_name(value) {
        let name = lit(&name);
        return Ok(quote! { rt.constant(#name)? });
    }
    let Value::Array(a) = value else {
        return value_tokens(value);
    };
    let items = a
        .iter()
        .map(|(k, v)| {
            let k = match k {
                Key::Int(i) => quote! { Key::Int(#i) },
                Key::Str(s) => {
                    let b = Literal::byte_string(s.as_bytes());
                    quote! { Key::Str(PhpString::from(&#b[..])) }
                }
            };
            let v = constant_tokens(v)?;
            Ok(quote! { a.insert(#k, #v); })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok(quote! { { let mut a = PhpArray::new(); #(#items)* Value::Array(a) } })
}

/// `get{Camelized}Service`, numbered when two ids give the same name.
fn method_names(graph: &Graph) -> Vec<String> {
    let mut seen = HashSet::new();
    graph
        .services
        .iter()
        .map(|d| {
            let base = if d.inline {
                "getInlineService".to_owned()
            } else {
                format!("get{}Service", Container::camelize(&d.id))
            };
            let mut name = base.clone();
            let mut n = 1;
            while !seen.insert(name.clone()) {
                n += 1;
                name = format!("{base}{n}");
            }
            name
        })
        .collect()
}

/// Emits the compiled container module.
#[expect(clippy::too_many_lines, reason = "one module, written in one place")]
pub fn emit(graph: &Graph, an: &Analysis, config: &RuntimeConfig) -> Result<String, Error> {
    let function: Vec<Ident> = (0..graph.services.len())
        .map(|i| Ident::new(&format!("service_{i}"), Span::call_site()))
        .collect();
    let names = method_names(graph);
    let mut e = Emitter {
        graph,
        an,
        function,
        names: names.clone(),
        deferred: HashSet::new(),
    };
    e.deferred = (0..graph.services.len())
        .flat_map(|i| e.deferred_inlines(i))
        .collect();
    let e = e;

    let mut parameters = Vec::new();
    let mut dynamic = Vec::new();
    for (name, value) in &graph.parameters {
        let at = || Location::Parameter(name.clone());
        if let Value::String(text) = value {
            let parts = env_parts(&text.to_string_lossy());
            if parts.iter().any(|p| matches!(p, StrPart::Env(_))) {
                // getDynamicParameter()
                let n = lit(name);
                let value = env_tokens(&parts);
                dynamic.push(quote! {
                    (#n.to_owned(), {
                        let f: ServiceFactory = Arc::new(|c: &Container| Ok(#value));
                        f
                    })
                });
                continue;
            }
        } else if holds_env(value) {
            return Err(Error::new(
                at(),
                "a parameter holding %env()% inside an array is not resolved by a compiled container yet",
            ));
        }
        if holds_constant(value) {
            // An enum case makes the parameter dynamic, as in PhpDumper.
            let n = lit(name);
            let value = constant_tokens(value)
                .map_err(|err| Error::new(Location::Parameter(name.clone()), err.message))?;
            dynamic.push(quote! {
                (#n.to_owned(), {
                    let rt = rt.clone();
                    let f: ServiceFactory = Arc::new(move |_: &Container| Ok(#value));
                    f
                })
            });
            continue;
        }
        let key = bytes(name);
        let value = value_tokens(value)
            .map_err(|err| Error::new(Location::Parameter(name.clone()), err.message))?;
        parameters.push(quote! { p.insert(Key::Str(PhpString::from(#key)), #value); });
    }

    let mut functions = Vec::new();
    let mut method_map = Vec::new();
    let mut methods = Vec::new();
    let mut synthetic_ids = Vec::new();
    // getService()'s `$this->{$method}($this)`, by method name.
    let mut located = Vec::new();
    for (i, d) in graph.services.iter().enumerate() {
        if d.id == CONTAINER_ID || e.deferred.contains(&i) {
            continue;
        }
        let name = lit(&names[i]);
        if d.synthetic {
            if !d.inline {
                synthetic_ids.push(lit(&d.id));
                let id = lit(&d.id);
                located.push(quote! {
                    #name => c.get(#id, InvalidBehavior::Exception)?.unwrap_or_default()
                });
            }
            continue;
        }
        if !d.inline {
            let f = &e.function[i];
            located.push(quote! { #name => #f(c, rt)? });
        }
        let f = &e.function[i];
        let doc = format!(" `{}` ({})", d.id, d.class);
        let body = if e.is_lazy_closure(d)? {
            e.lazy_closure_body(d)?
        } else if d.lazy {
            let real = Ident::new(&format!("service_{i}_real"), Span::call_site());
            let real_body = e.body(i)?;
            let real_doc = format!(" The real instance of the lazy `{}` ({})", d.id, d.class);
            let this = e.is_own_ghost(d).then(|| quote! { , this: &Value });
            functions.push(quote! {
                #[doc = #real_doc]
                #[allow(unused_variables, reason = "a service may need neither the container nor the creator")]
                fn #real(c: &Container, rt: &ServiceCreator #this) -> Result<Value> {
                    #real_body
                }
            });
            e.lazy_body(i, &real)?
        } else {
            e.body(i)?
        };
        functions.push(quote! {
            #[doc = #doc]
            #[allow(unused_variables, reason = "a service may need neither the container nor the creator")]
            fn #f(c: &Container, rt: &ServiceCreator) -> Result<Value> {
                #body
            }
        });
        if !d.inline && d.public {
            let id = lit(&d.id);
            let name = lit(&names[i]);
            method_map.push(quote! { (#id.to_owned(), #name.to_owned()) });
            methods.push(quote! { (#name.to_owned(), method(#f)) });
        }
    }

    // A public alias of a private service gets a method of its own.
    let mut aliases = Vec::new();
    for (alias, t) in &an.public_aliases {
        if graph
            .aliases
            .iter()
            .any(|a| &a.id == alias && a.deprecation.is_some())
        {
            continue;
        }
        let target = &graph.services[*t];
        let a = lit(alias);
        if target.public || target.synthetic || target.id == CONTAINER_ID {
            let tid = lit(&target.id);
            aliases.push(quote! { (#a.to_owned(), #tid.to_owned()) });
        } else {
            let f = &e.function[*t];
            let name = lit(&names[*t]);
            method_map.push(quote! { (#a.to_owned(), #name.to_owned()) });
            methods.push(quote! { (#name.to_owned(), method(#f)) });
        }
    }

    // addDeprecatedAliases(): a deprecated alias, public or not, is a
    // method that triggers its deprecation and gets its target.
    let mut seen: HashSet<String> = names.iter().cloned().collect();
    for (k, a) in graph.aliases.iter().enumerate() {
        let Some(dep) = &a.deprecation else {
            continue;
        };
        let base = format!("get{}Service", Container::camelize(&a.id));
        let mut name = base.clone();
        let mut n = 1;
        while !seen.insert(name.clone()) {
            n += 1;
            name = format!("{base}{n}");
        }
        let f = Ident::new(&format!("alias_{k}"), Span::call_site());
        let doc = format!(" The deprecated alias `{}` of `{}`", a.id, a.target);
        let (package, version, message) = (
            bytes(&dep.package),
            bytes(&dep.version),
            bytes(&dep.message),
        );
        let target = lit(&a.target);
        functions.push(quote! {
            #[doc = #doc]
            #[allow(unused_variables, reason = "the creator is not used")]
            fn #f(c: &Container, rt: &ServiceCreator) -> Result<Value> {
                trigger_deprecation(#package, #version, #message);
                Ok(c.get(#target, InvalidBehavior::Exception)?.unwrap_or_default())
            }
        });
        let (a, name) = (lit(&a.id), lit(&name));
        method_map.push(quote! { (#a.to_owned(), #name.to_owned()) });
        methods.push(quote! { (#name.to_owned(), method(#f)) });
    }

    let removed_ids = config.removed_ids.iter().map(|id| lit(id));
    let class = lit(&config.class);

    let file = quote! {
        use std::sync::Arc;

        #[allow(unused_imports, reason = "what a container uses depends on its services")]
        use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
        #[allow(unused_imports, reason = "what a container uses depends on its services")]
        use symfony_dependency_injection::service_creator::{
            Factory, trigger_deprecation,
        };
        #[allow(unused_imports, reason = "what a container uses depends on its services")]
        use symfony_dependency_injection::service_object::{call_method, self_referencing};
        #[allow(unused_imports, reason = "what a container uses depends on its services")]
        use symfony_dependency_injection::argument::RewindableGenerator;
        #[allow(unused_imports, reason = "what a container uses depends on its services")]
        use symfony_dependency_injection::argument::EnvClosure;
        #[allow(unused_imports, reason = "what a container uses depends on its services")]
        use symfony_dependency_injection::argument::rewindable_generator::Generator;
        #[allow(unused_imports, reason = "what a container uses depends on its services")]
        use symfony_dependency_injection::closure::Closure;
        #[allow(unused_imports, reason = "what a container uses depends on its services")]
        use symfony_dependency_injection::service_locator::{ArgumentFactory, ServiceLocator};
        #[allow(unused_imports, reason = "what a container uses depends on its services")]
        use symfony_dependency_injection::{
            ClassRegistry, Container, ContainerClass, Error, InvalidBehavior, ParameterBag,
            Result, ServiceCreator, ServiceFactory,
        };

        /// The container's class name.
        pub const CLASS: &str = #class;

        /// The compiled parameters.
        pub fn parameters() -> PhpArray {
            let mut p = PhpArray::new();
            #(#parameters)*
            p
        }

        /// The container class: its method map, methods, aliases,
        /// synthetic ids and removed ids.
        pub fn container_class(registry: Arc<ClassRegistry>) -> ContainerClass {
            let rt = ServiceCreator::new(registry);
            let method = |f: fn(&Container, &ServiceCreator) -> Result<Value>| -> ServiceFactory {
                let rt = rt.clone();
                Arc::new(move |c: &Container| f(c, &rt))
            };
            ContainerClass {
                class: Some(CLASS.to_owned()),
                method_map: vec![#(#method_map),*],
                methods: vec![#(#methods),*],
                aliases: vec![#(#aliases),*],
                synthetic_ids: vec![#(#synthetic_ids.to_owned()),*],
                removed_ids: vec![#(#removed_ids.to_owned()),*],
                dynamic_parameters: vec![#(#dynamic),*],
                ..ContainerClass::default()
            }
        }

        /// `new ProjectServiceContainer()`: compiled, with its parameters
        /// frozen.
        pub fn container(registry: Arc<ClassRegistry>) -> Result<Arc<Container>> {
            let c = Container::from_class(
                Some(ParameterBag::frozen(parameters(), Vec::new(), Vec::new())),
                container_class(registry),
            );
            c.compile()?;
            Ok(c)
        }

        /// A closure or generator of the container ran while the
        /// container was being dropped.
        #[allow(dead_code, reason = "used by closures and generators only")]
        fn container_gone() -> Error {
            Error::runtime("The container of this closure or generator no longer exists.")
        }

        /// `Container::getService()`, the factory of the service
        /// locators: `[registry, id, method, load]` of a located service.
        #[allow(dead_code, reason = "used by service locators only")]
        fn get_service(c: &Container, rt: &ServiceCreator, arguments: &[Value]) -> Result<Value> {
            let text = |i: usize| match arguments.get(i) {
                Some(Value::String(s)) => s.to_string_lossy().into_owned(),
                _ => String::new(),
            };
            let (registry, id) = (text(0), text(1));
            if id == "service_container" {
                return Ok(c.to_value());
            }
            if matches!(arguments.get(2), None | Some(Value::Null)) {
                let service = match registry.as_str() {
                    "services" => c.shared_service(&id),
                    "privates" => c.private_service(&id),
                    _ => None,
                };
                return Ok(service.unwrap_or_default());
            }
            // The service's function reads and fills its registry.
            Ok(match text(2).as_str() {
                #(#located,)*
                method => {
                    return Err(Error::runtime(format!(
                        "Call to undefined method {}::{method}()",
                        CLASS
                    )));
                }
            })
        }

        #(#functions)*
    };
    let syntax = syn::parse2::<syn::File>(file)
        .map_err(|err| Error::new(Location::Unknown, format!("internal: {err}")))?;
    Ok(format!(
        "// @generated by symfony-di-emitter: a compiled container.\n\n{}",
        prettyplease::unparse(&syntax)
    ))
}
