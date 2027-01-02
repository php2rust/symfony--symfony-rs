//! The collections of Doctrine in the class table, where `class_exists()`,
//! `new ReflectionClass()` and the components look for a class.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::reflection::{ClassInfo, MethodInfo, ParameterInfo};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rust_doctrine_collections::object::ARRAY_COLLECTION;
use symfony_type_info::class_table;

const COLLECTION: &str = "Doctrine\\Common\\Collections\\Collection";
const PERSISTENT_COLLECTION: &str = "Doctrine\\ORM\\PersistentCollection";

/// Declares the collections and their interfaces, as PHP's autoloader finds
/// them; an application's own declarations stay.
pub fn declare() {
    let name = |short: &str| format!("Doctrine\\Common\\Collections\\{short}");
    for (interface, parents) in [
        (
            name("ReadableCollection"),
            vec!["Countable".to_owned(), "IteratorAggregate".to_owned()],
        ),
        (name("Selectable"), Vec::new()),
        (
            COLLECTION.to_owned(),
            vec![name("ReadableCollection"), "ArrayAccess".to_owned()],
        ),
    ] {
        if !class_table::exists(&interface) {
            let parents: Vec<&str> = parents.iter().map(String::as_str).collect();
            class_table::declare_interface(&interface, &parents);
        }
    }
    if !class_table::exists(ARRAY_COLLECTION) {
        let mut constructor = MethodInfo::new("__construct").parameter(
            ParameterInfo::new("elements")
                .typed("array")
                .optional(Value::Array(PhpArray::new())),
        );
        ARRAY_COLLECTION.clone_into(&mut constructor.class);
        let info = ClassInfo::new(ARRAY_COLLECTION)
            .implements(COLLECTION)
            .implements(&name("Selectable"))
            .implements("Stringable")
            .method(constructor);
        class_table::declare_class(info);
    }
    if !class_table::exists(PERSISTENT_COLLECTION) {
        let parent = name("AbstractLazyCollection");
        let info = ClassInfo::new(&parent)
            .implements(COLLECTION)
            .implements(&name("Selectable"));
        class_table::declare_class(info.clone());
        let collection = ClassInfo::new(PERSISTENT_COLLECTION).extends(&info);
        class_table::declare_class(collection);
    }
}
