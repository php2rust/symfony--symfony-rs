//! `new \ReflectionClass($class)` for the data classes of forms: the
//! classes the program declares in the class table (symfony/type-info) or
//! in the class runtime (symfony-php-classes).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::reflection::{ClassInfo, MethodInfo, PropertyInfo, Type};
use php2rs_compatibility_tools::value::{Object, PhpArray};
use symfony_type_info::class_table;

/// A reflected class: its description, with what [`ClassInfo`] does not
/// hold.
#[derive(Debug, Clone)]
pub struct ReflectionClass {
    /// The class as PHP reflects it.
    pub info: ClassInfo,
    /// `isPromoted()`: the promoted properties the class itself declares.
    promoted: Vec<String>,
    /// `getHook(\PropertyHookType::Set)` of the properties.
    set_hooks: Vec<(String, MethodInfo)>,
}

impl ReflectionClass {
    /// `new \ReflectionClass($class)`; `None` for a class that does not
    /// exist.
    pub fn new(class: &str) -> Option<Self> {
        let class = class.trim_start_matches('\\');
        let entry = class_table::get(class);
        let user = symfony_php_classes::class(class);
        let info = match (&entry, &user) {
            (_, Some(user)) => user.info.clone(),
            (Some(entry), None) => entry.info.clone(),
            (None, None) => return None,
        };
        let mut promoted = entry
            .as_ref()
            .map_or_default(|entry| entry.source.promoted_properties.clone());
        if let Some(user) = &user {
            promoted.extend(
                info.properties
                    .iter()
                    .filter(|property| user.promotes(&property.name))
                    .map(|property| property.name.clone()),
            );
        }
        Some(Self {
            info,
            promoted,
            set_hooks: entry.map_or_default(|entry| entry.source.set_hooks.clone()),
        })
    }

    /// `new \ReflectionClass($object)`; `None` for an object that does not
    /// describe its class.
    pub fn of_object(object: &Object) -> Option<Self> {
        Self::new(object.class()).or_else(|| {
            object.class_info().map(|info| Self {
                info: info.clone(),
                promoted: Vec::new(),
                set_hooks: Vec::new(),
            })
        })
    }

    /// `getParentClass()`.
    pub fn parent(&self) -> Option<Self> {
        self.info
            .parents
            .first()
            .and_then(|parent| Self::new(parent))
    }

    /// `getProperty($name)->isPromoted()`: a property is promoted in the
    /// class that declares it.
    pub fn is_promoted(&self, property: &PropertyInfo) -> bool {
        if property.class.eq_ignore_ascii_case(&self.info.name) {
            return self.promoted.contains(&property.name);
        }
        Self::new(&property.class).is_some_and(|class| class.promoted.contains(&property.name))
    }

    /// `getProperty($name)->getHook(\PropertyHookType::Set)`.
    pub fn set_hook(&self, property: &PropertyInfo) -> Option<MethodInfo> {
        let find = |class: &Self| {
            class
                .set_hooks
                .iter()
                .find(|(name, _)| *name == property.name)
                .map(|(_, hook)| hook.clone())
        };
        find(self).or_else(|| Self::new(&property.class).as_ref().and_then(find))
    }

    /// The property as `new \ReflectionProperty($class, $name)` finds it,
    /// in the class or, for a private one, in its parents.
    pub fn property_or_inherited(&self, name: &str) -> Option<(Self, PropertyInfo)> {
        let mut class = self.clone();
        loop {
            if let Some(property) = class.info.get_property(name) {
                let property = property.clone();
                return Some((class, property));
            }
            class = class.parent()?;
        }
    }
}

/// `getType()` as a `\ReflectionNamedType`: `getName()` and
/// `allowsNull()`. `None` for no type, a union or an intersection.
pub fn named_type(ty: Option<&Type>) -> Option<(String, bool)> {
    symfony_type_info::reflection::named(ty?).map(|(name, nullable)| (name.to_owned(), nullable))
}

/// `(new \ReflectionClass($class))->getAttributes($attribute,
/// \ReflectionAttribute::IS_INSTANCEOF)[0]`: the arguments of the first
/// attribute of that class.
pub fn class_attribute(class: &str, attribute: &str) -> Option<PhpArray> {
    symfony_php_classes::class_attributes(class.trim_start_matches('\\'))
        .into_iter()
        .find(|a| {
            a.name.eq_ignore_ascii_case(attribute) || symfony_php_classes::is_a(&a.name, attribute)
        })
        .map(|a| a.arguments)
}
