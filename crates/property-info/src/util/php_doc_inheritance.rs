//! Port of Symfony\Component\PropertyInfo\Util\PhpDocInheritance.php: finds
//! the members that a method, a parameter or a property inherits its
//! `PHPDoc` from, like `PHPStan` does. PHP's reflection is a lookup in
//! [`class_table`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info Util/PhpDocInheritance.php

use php2rs_compatibility_tools::value::reflection::{
    MethodInfo, ParameterInfo, PropertyInfo, Type, Visibility,
};
use symfony_type_info::class_table::{self, ClassEntry};
use symfony_type_info::ty::Identifier;
use symfony_type_info::{Type as DocType, TypeIdentifier};

/// `\ReflectionMethod|\ReflectionParameter|\ReflectionProperty`: a member
/// that can have a type in a doc comment.
#[derive(Debug, Clone, PartialEq)]
pub enum Member {
    /// A method.
    Method(MethodInfo),
    /// A parameter of a method, with its position.
    Parameter { method: MethodInfo, position: usize },
    /// A property.
    Property(PropertyInfo),
}

/// A member that another one overrides.
#[derive(Debug, Clone, PartialEq)]
pub struct OverriddenMember {
    /// The member.
    pub member: Member,
    /// The class or trait where its doc block is written.
    pub doc_class: String,
    /// The class that `self` refers to in the doc block.
    pub self_class: String,
}

impl Member {
    /// The parameter `position` of `method`.
    pub const fn parameter(method: MethodInfo, position: usize) -> Self {
        Self::Parameter { method, position }
    }

    /// The name of the class that declares the member.
    pub(crate) fn declaring_class(&self) -> &str {
        match self {
            Self::Method(method) | Self::Parameter { method, .. } => &method.class,
            Self::Property(property) => &property.class,
        }
    }

    /// The parameter itself, for a parameter.
    pub fn as_parameter(&self) -> Option<&ParameterInfo> {
        match self {
            Self::Parameter { method, position } => method.parameters.get(*position),
            _ => None,
        }
    }

    /// `isPrivate()`.
    fn is_private(&self) -> bool {
        match self {
            Self::Method(method) | Self::Parameter { method, .. } => {
                method.visibility == Visibility::Private
            }
            Self::Property(property) => property.visibility == Visibility::Private,
        }
    }

    /// The return type of a method, the type of a parameter or a property.
    fn native_type(&self) -> Option<&Type> {
        match self {
            Self::Method(method) => method.return_type.as_ref(),
            Self::Parameter { method, position } => {
                method.parameters.get(*position).and_then(|p| p.ty.as_ref())
            }
            Self::Property(property) => property.ty.as_ref(),
        }
    }

    /// `getDocComment()` of the method or the property, for a parameter of
    /// its method.
    pub fn doc_comment(&self) -> Option<String> {
        let entry = class_table::get(self.declaring_class())?;
        match self {
            Self::Method(method) | Self::Parameter { method, .. } => {
                entry.source.method_doc_comment(&method.name)
            }
            Self::Property(property) => entry.source.property_doc_comment(&property.name),
        }
        .filter(|doc| !doc.is_empty())
        .map(str::to_owned)
    }
}

/// `$reflectionProperty->isPromoted()`.
pub(crate) fn is_promoted(property: &PropertyInfo) -> bool {
    class_table::get(&property.class).is_some_and(|declaring| {
        declaring
            .source
            .promoted_properties
            .contains(&property.name)
    })
}

/// `getConstructorParameter()`: the parameter `name` of a constructor.
pub(crate) fn constructor_parameter(
    constructor: Option<&MethodInfo>,
    name: &str,
) -> Option<Member> {
    let constructor = constructor?;
    let position = constructor.parameters.iter().position(|p| p.name == name)?;
    Some(Member::parameter(constructor.clone(), position))
}

/// The parameter of the constructor of `class` that is named `name`.
pub(crate) fn constructor_parameter_of(class: &str, name: &str) -> Option<Member> {
    class_table::get(class).and_then(|entry| constructor_parameter(entry.info.constructor(), name))
}

/// `getDeclaringTrait()`: the trait where a method or a property is
/// written, since reflection gives the class using the trait as their
/// declaring class.
fn declaring_trait(member: &Member) -> Option<String> {
    let class = class_table::get(member.declaring_class())?;
    match member {
        Member::Method(method) | Member::Parameter { method, .. } => {
            class.source.method_trait(&method.name).map(str::to_owned)
        }
        Member::Property(property) => declaring_trait_of_property(
            property,
            class.source.property_doc_comment(&property.name),
            &class,
            0,
        ),
    }
}

/// `getDeclaringTrait()` for a property: a class can declare a property of
/// its traits again, with another doc comment.
fn declaring_trait_of_property(
    property: &PropertyInfo,
    doc_comment: Option<&str>,
    class: &ClassEntry,
    depth: usize,
) -> Option<String> {
    // A trait cannot use itself; the depth guards against a broken class
    // table.
    if depth > 64 {
        return None;
    }
    class.source.traits.iter().find_map(|name| {
        let entry = class_table::get(name)?;
        declaring_trait_of_property(property, doc_comment, &entry, depth + 1).or_else(|| {
            (entry.info.has_property(&property.name)
                && entry.source.property_doc_comment(&property.name) == doc_comment)
                .then(|| entry.info.name.clone())
        })
    })
}

/// `getMember()`: the member of `class` with the name of `member`.
fn member_of(class: &ClassEntry, member: &Member) -> Option<Member> {
    match member {
        Member::Method(method) | Member::Parameter { method, .. } => class
            .info
            .get_method(&method.name)
            .cloned()
            .map(Member::Method),
        Member::Property(property) => class
            .info
            .get_property(&property.name)
            .cloned()
            .map(Member::Property),
    }
}

/// The interfaces the class implements itself: the ones of its parent and
/// of other interfaces are reached from there.
fn own_interfaces(class: &ClassEntry, parent: Option<&ClassEntry>) -> Vec<String> {
    let contains =
        |names: &[String], name: &str| names.iter().any(|n| n.eq_ignore_ascii_case(name));
    let mut interfaces = class.info.interfaces.clone();
    if let Some(parent) = parent {
        let of_parent = class_table::class_implements(&parent.info.name);
        interfaces.retain(|name| !contains(&of_parent, name));
    }
    for interface in interfaces.clone() {
        let inherited = class_table::class_implements(&interface);
        interfaces.retain(|name| !contains(&inherited, name));
    }
    interfaces
}

/// `getOverriddenMembers($member, $selfClass)`: the members that a method,
/// a parameter or a property overrides or implements, nearest first.
///
/// The parent class comes first, then the interfaces in the order of their
/// declaration, then the abstract methods of the traits, each one followed
/// by the members that it overrides itself. Parameters are matched by
/// position, except the ones of constructors, which are matched by name,
/// like promoted properties.
pub fn overridden_members(member: &Member, self_class: Option<&str>) -> Vec<OverriddenMember> {
    let mut members = Vec::new();
    add_overridden_members(member, self_class, 0, &mut members);
    members
}

fn add_overridden_members(
    member: &Member,
    self_class: Option<&str>,
    depth: usize,
    members: &mut Vec<OverriddenMember>,
) {
    if depth > 64 {
        return;
    }
    if let Member::Property(property) = member
        && is_promoted(property)
    {
        if let Some(parameter) = constructor_parameter_of(&property.class, &property.name) {
            add_overridden_members(&parameter, self_class, depth + 1, members);
        }
        return;
    }

    if let Member::Parameter { method, position } = member {
        let mut sources = Vec::new();
        add_overridden_members(
            &Member::Method(method.clone()),
            None,
            depth + 1,
            &mut sources,
        );
        for OverriddenMember {
            member: source,
            doc_class,
            self_class,
        } in sources
        {
            let Member::Method(overridden) = source else {
                continue;
            };
            let parameter = if method.name == "__construct" {
                member
                    .as_parameter()
                    .and_then(|p| constructor_parameter(Some(&overridden), &p.name))
            } else {
                (*position < overridden.parameters.len())
                    .then(|| Member::parameter(overridden, *position))
            };
            if let Some(parameter) = parameter {
                members.push(OverriddenMember {
                    member: parameter,
                    doc_class,
                    self_class,
                });
            }
        }
        return;
    }

    for (source, source_self_class) in direct_sources(member, self_class) {
        let doc_class =
            declaring_trait(&source).unwrap_or_else(|| source.declaring_class().to_owned());
        members.push(OverriddenMember {
            member: source.clone(),
            doc_class,
            self_class: source_self_class.clone(),
        });

        // the constructor that promotes a property documents it too
        if let Member::Property(property) = &source
            && is_promoted(property)
            && let Some(parameter) = constructor_parameter_of(&property.class, &property.name)
        {
            let doc_class = declaring_trait(&parameter)
                .unwrap_or_else(|| parameter.declaring_class().to_owned());
            members.push(OverriddenMember {
                member: parameter,
                doc_class,
                self_class: source_self_class.clone(),
            });
        }

        add_overridden_members(&source, Some(&source_self_class), depth + 1, members);
    }
}

/// The members that `member` overrides directly, each with the class that
/// `self` refers to in its doc block.
fn direct_sources(member: &Member, self_class: Option<&str>) -> Vec<(Member, String)> {
    let Some(class) = class_table::get(member.declaring_class()) else {
        return Vec::new();
    };
    let mut sources = Vec::new();
    let mut add = |source: Member| {
        let class = source.declaring_class().to_owned();
        sources.push((source, class));
    };

    let parent = class.info.parent().and_then(class_table::get);
    if let Some(source) = parent
        .as_ref()
        .and_then(|parent| member_of(parent, member))
        .filter(|source| !source.is_private())
    {
        add(source);
    }

    for interface in own_interfaces(&class, parent.as_deref()) {
        if let Some(source) =
            class_table::get(&interface).and_then(|interface| member_of(&interface, member))
        {
            add(source);
        }
    }

    if let Member::Method(method) = member {
        for name in &class.source.traits {
            let Some(entry) = class_table::get(name) else {
                continue;
            };
            let is_abstract = entry
                .source
                .abstract_methods
                .iter()
                .any(|m| m.eq_ignore_ascii_case(&method.name));
            if let Some(source) = member_of(&entry, member).filter(|_| is_abstract) {
                sources.push((source, self_class.unwrap_or(&class.info.name).to_owned()));
            }
        }
    }

    sources
}

/// What `getInheritedDocBlock()` of the extractors returns.
pub(crate) enum Inheritance<T> {
    /// The doc block that the member inherits.
    DocBlock(T),
    /// `null`: the member inherits no doc block.
    None,
    /// `false`: the native type of the member is more precise than the type
    /// of the doc block.
    NativeTypeIsMorePrecise,
}

impl<T> Inheritance<T> {
    /// The doc block, if there is one.
    pub fn into_doc_block(self) -> Option<T> {
        match self {
            Self::DocBlock(doc_block) => Some(doc_block),
            Self::None | Self::NativeTypeIsMorePrecise => None,
        }
    }
}

/// `hasSameNativeType()`: whether a member has the same native type as the
/// member that it inherits a `PHPDoc` type from, or whether that member has
/// no native type.
pub fn has_same_native_type(member: &Member, source: &Member, source_self_class: &str) -> bool {
    let Some(source_type) = source.native_type() else {
        return true;
    };
    let Some(ty) = member.native_type() else {
        return false;
    };
    resolve_native_type(ty, member.declaring_class()).to_string()
        == resolve_native_type(source_type, source_self_class).to_string()
}

/// `resolveNativeType()`: `self` and `parent` replaced with the classes
/// they refer to, as PHP does since 8.5 for the members of classes, but not
/// for the members of traits.
fn resolve_native_type(ty: &Type, self_class: &str) -> Type {
    match ty {
        Type::Named(name) if name.eq_ignore_ascii_case("self") => {
            Type::Named(self_class.to_owned())
        }
        Type::Named(name) if name.eq_ignore_ascii_case("parent") => {
            Type::Named(class_table::get_parent_class(self_class).unwrap_or_else(|| name.clone()))
        }
        Type::Named(_) => ty.clone(),
        Type::Intersection(types) => Type::Intersection(
            types
                .iter()
                .map(|ty| resolve_native_type(ty, self_class))
                .collect(),
        ),
        Type::Union(types) => Type::Union(
            types
                .iter()
                .map(|ty| resolve_native_type(ty, self_class))
                .collect(),
        ),
    }
}

/// `fitsAddedNativeType()`: whether an inherited `PHPDoc` type fits in the
/// native type that a member adds to the member that it overrides.
pub fn fits_added_native_type(ty: &DocType, member: &Member, source: &Member) -> bool {
    if source.native_type().is_some() {
        return true;
    }
    let Some(native_type) = member.native_type() else {
        return true;
    };

    let class = member.declaring_class();
    let native_type = resolve_native_type(native_type, class).to_string();
    let native_types: Vec<&str> = match native_type.strip_prefix('?') {
        Some(native_type) => vec!["null", native_type],
        None => native_type.split('|').collect(),
    };
    let types = match ty {
        DocType::Union(_) | DocType::Nullable(_) => ty.get_types().unwrap_or_default(),
        _ => std::slice::from_ref(ty),
    };
    types
        .iter()
        .all(|ty| native_types.iter().any(|native| fits(ty, native, class)))
}

/// Whether a type fits in one native type of a member of `class`.
fn fits(ty: &DocType, native_type: &str, class: &str) -> bool {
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
