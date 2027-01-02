//! The members that a method, a parameter or a property overrides or
//! implements: where [`super::PhpDocAwareReflectionTypeResolver`] looks for
//! the tag of a member that has none of its own.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeResolver/PhpDocAwareReflectionTypeResolver.php

use php2rs_compatibility_tools::value::reflection::{
    MethodInfo, ParameterInfo, PropertyInfo, Type, Visibility,
};

use crate::reflection::{Function, Subject};
use crate::ty::Identifier;
use crate::type_context_factory::declaring_trait;
use crate::{TypeIdentifier, class_table};

const CONSTRUCTOR: &str = "__construct";

/// `\ReflectionMethod|\ReflectionParameter|\ReflectionProperty`.
#[derive(Debug, Clone)]
pub(super) enum Member {
    Method(MethodInfo),
    Parameter(MethodInfo, ParameterInfo),
    Property(PropertyInfo),
}

/// A member that another one overrides or implements.
#[derive(Debug)]
pub(super) struct Source {
    pub member: Member,
    /// The class where its doc comment is written.
    pub doc_class: String,
    /// The class that `self` refers to in it.
    pub self_class: String,
}

impl Member {
    /// The member of a subject; `None` for a function outside a class and
    /// for what is no member.
    pub fn of(subject: &Subject<'_>) -> Option<Self> {
        match subject {
            Subject::Property(property) => Some(Self::Property((*property).clone())),
            Subject::Function(Function::Method(method)) => Some(Self::Method((*method).clone())),
            Subject::Parameter {
                function: Function::Method(method),
                parameter,
            } => Some(Self::Parameter((*method).clone(), (*parameter).clone())),
            _ => None,
        }
    }

    pub const fn as_subject(&self) -> Subject<'_> {
        match self {
            Self::Method(method) => Subject::Function(Function::Method(method)),
            Self::Parameter(method, parameter) => Subject::Parameter {
                function: Function::Method(method),
                parameter,
            },
            Self::Property(property) => Subject::Property(property),
        }
    }

    /// `getDeclaringClass()->name`.
    pub fn declaring_class(&self) -> &str {
        match self {
            Self::Method(method) | Self::Parameter(method, _) => &method.class,
            Self::Property(property) => &property.class,
        }
    }

    const fn is_private(&self) -> bool {
        let visibility = match self {
            Self::Method(method) | Self::Parameter(method, _) => method.visibility,
            Self::Property(property) => property.visibility,
        };
        matches!(visibility, Visibility::Private)
    }

    /// `getReturnType()` of a method, `getType()` of the others.
    pub const fn native_type(&self) -> Option<&Type> {
        match self {
            Self::Method(method) => method.return_type.as_ref(),
            Self::Parameter(_, parameter) => parameter.ty.as_ref(),
            Self::Property(property) => property.ty.as_ref(),
        }
    }

    /// `getOverriddenMembers()`: the members that this one overrides or
    /// implements, nearest first.
    ///
    /// The parent class comes first, then the interfaces in the order of
    /// their declaration, then the abstract methods of the traits, each one
    /// followed by the members that it overrides itself. Parameters are
    /// matched by position, except the ones of constructors, which are
    /// matched by name, like promoted properties.
    pub fn overridden_members(&self) -> Vec<Source> {
        overridden(self, None, 0)
    }

    /// `hasSameNativeType()`: `source`, where `self` refers to
    /// `source_self_class`, has the native type of this member or none.
    pub fn has_same_native_type(&self, source: &Self, source_self_class: &str) -> bool {
        let Some(source_type) = source.native_type() else {
            return true;
        };
        self.native_type().is_some_and(|ty| {
            resolve_names(ty, self.declaring_class())
                == resolve_names(source_type, source_self_class)
        })
    }

    /// `fitsAddedNativeType()`: whether an inherited `PHPDoc` type fits in
    /// the native type that this member adds to `source`, the member that
    /// it overrides.
    pub fn fits_added_native_type(&self, ty: &crate::Type, source: &Self) -> bool {
        if source.native_type().is_some() {
            return true;
        }
        let Some(native_type) = self.native_type() else {
            return true;
        };
        let class = self.declaring_class();
        let native_type = resolve_names(native_type, class);
        let native_types: Vec<&str> = match native_type.strip_prefix('?') {
            Some(native_type) => vec!["null", native_type],
            None => native_type.split('|').collect(),
        };
        let types = match ty {
            crate::Type::Union(_) | crate::Type::Nullable(_) => ty.get_types().unwrap_or_default(),
            _ => std::slice::from_ref(ty),
        };
        types
            .iter()
            .all(|ty| native_types.iter().any(|native| fits(ty, native, class)))
    }
}

/// Whether a type fits in one native type of a member of `class`.
fn fits(ty: &crate::Type, native_type: &str, class: &str) -> bool {
    use TypeIdentifier as T;
    match native_type {
        "mixed" => true,
        "bool" => ty.is_identified_by(&[T::Bool.into(), T::False.into(), T::True.into()]),
        "iterable" => ty.is_identified_by(&[
            T::Iterable.into(),
            T::Array.into(),
            Identifier::Name("Traversable"),
        ]),
        "callable" => ty.is_identified_by(&[T::Callable.into(), Identifier::Name("Closure")]),
        "static" => ty.is_identified_by(&[Identifier::Name(class)]),
        _ => ty.is_identified_by(&[Identifier::Name(native_type)]),
    }
}

fn overridden(member: &Member, self_class: Option<&str>, depth: usize) -> Vec<Source> {
    // A class that extends itself is a broken declaration; PHP cannot load
    // it.
    if depth >= 64 {
        return Vec::new();
    }
    match member {
        Member::Parameter(method, parameter) => {
            let position = method
                .parameters
                .iter()
                .position(|p| p.name == parameter.name);
            overridden_parameters(method, &parameter.name, position, depth)
        }
        Member::Property(property) if is_promoted(property) => {
            let constructor = class_table::get(&property.class)
                .and_then(|e| e.info.get_method(CONSTRUCTOR).cloned());
            match constructor {
                Some(constructor) if parameter_named(&constructor, &property.name).is_some() => {
                    overridden_parameters(&constructor, &property.name, None, depth)
                }
                _ => Vec::new(),
            }
        }
        Member::Method(_) | Member::Property(_) => {
            let mut sources = Vec::new();
            for (source, source_self_class) in nearest(member, self_class) {
                let doc_class = declaring_trait(&source.as_subject(), source.declaring_class())
                    .unwrap_or_else(|| source.declaring_class().to_owned());
                let below = overridden(&source, Some(&source_self_class), depth + 1);
                sources.push(Source {
                    member: source,
                    doc_class,
                    self_class: source_self_class,
                });
                sources.extend(below);
            }
            sources
        }
    }
}

/// The parameters of the overridden methods: at `position`, or named `name`
/// for a constructor.
fn overridden_parameters(
    method: &MethodInfo,
    name: &str,
    position: Option<usize>,
    depth: usize,
) -> Vec<Source> {
    let is_constructor = method.name == CONSTRUCTOR;
    overridden(&Member::Method(method.clone()), None, depth + 1)
        .into_iter()
        .filter_map(|source| {
            let Member::Method(overridden) = source.member else {
                return None;
            };
            let parameter = if is_constructor {
                parameter_named(&overridden, name)
            } else {
                overridden.parameters.get(position?)
            }?
            .clone();
            Some(Source {
                member: Member::Parameter(overridden, parameter),
                ..source
            })
        })
        .collect()
}

/// The members that `member` overrides or implements directly, each with
/// the class that `self` refers to in it.
fn nearest(member: &Member, self_class: Option<&str>) -> Vec<(Member, String)> {
    let Some(class) = class_table::get(member.declaring_class()) else {
        return Vec::new();
    };
    let mut sources = Vec::new();
    let mut add = |source: Member| {
        let declaring_class = source.declaring_class().to_owned();
        sources.push((source, declaring_class));
    };

    if let Some(source) = class.info.parent().and_then(|p| same_member(p, member))
        && !source.is_private()
    {
        add(source);
    }
    for interface in class_table::own_interfaces(&class.info.name) {
        if let Some(source) = same_member(&interface, member) {
            add(source);
        }
    }

    if let Member::Method(method) = member {
        for name in &class.source.traits {
            let is_abstract = class_table::get(name).is_some_and(|t| {
                t.source
                    .abstract_methods
                    .iter()
                    .any(|m| m.eq_ignore_ascii_case(&method.name))
            });
            if is_abstract && let Some(source) = same_member(name, member) {
                sources.push((source, self_class.unwrap_or(&class.info.name).to_owned()));
            }
        }
    }
    sources
}

/// `getMember()`: the method or the property of `class` with the name of
/// `member`.
fn same_member(class: &str, member: &Member) -> Option<Member> {
    let entry = class_table::get(class)?;
    match member {
        Member::Property(property) => entry
            .info
            .get_property(&property.name)
            .cloned()
            .map(Member::Property),
        Member::Method(method) | Member::Parameter(method, _) => entry
            .info
            .get_method(&method.name)
            .cloned()
            .map(Member::Method),
    }
}

fn is_promoted(property: &PropertyInfo) -> bool {
    class_table::get(&property.class)
        .is_some_and(|e| e.source.promoted_properties.contains(&property.name))
}

/// `getConstructorParameter()`.
fn parameter_named<'a>(method: &'a MethodInfo, name: &str) -> Option<&'a ParameterInfo> {
    method.parameters.iter().find(|p| p.name == name)
}

/// The type as PHP writes it, with the class names of `self` and `parent`:
/// PHP resolves them in the members of classes since 8.5, but not in the
/// members of traits.
fn resolve_names(ty: &Type, self_class: &str) -> String {
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '\\';
    let text = ty.to_string();
    let mut resolved = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find(is_name) {
        let (before, from) = rest.split_at(start);
        let (name, after) = from.split_at(from.find(|c| !is_name(c)).unwrap_or(from.len()));
        resolved.push_str(before);
        let parent = || class_table::get_parent_class(self_class);
        if name.eq_ignore_ascii_case("self") {
            resolved.push_str(self_class);
        } else if name.eq_ignore_ascii_case("parent")
            && let Some(parent) = parent()
        {
            resolved.push_str(&parent);
        } else {
            resolved.push_str(name);
        }
        rest = after;
    }
    resolved.push_str(rest);
    resolved
}
