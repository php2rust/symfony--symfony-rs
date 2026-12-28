//! The classes `RequestPayloadValueResolverTest.php` declares (the DTOs the
//! payloads are mapped to), as the serializer and the validator see them:
//! each is declared in the class table of `symfony-type-info` with its
//! properties, constructor and attributes, and its objects keep their
//! property values in a [`PropertyStore`]. The serializer creates them
//! through `symfony_serializer::php::register_class`.
//!
//! http-foundation's `File` and `UploadedFile` are declared too: PHP's
//! validator loads the (empty) metadata of an uploaded file's class.
//!
//! Upstream: none

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyKind, PropertyStore, Visibility,
};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use symfony_type_info::class_table::{self, ClassKind, ClassSource};
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};

/// The namespace of the test file.
pub const NAMESPACE: &str = "Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolver\\";

/// `Symfony\Component\HttpFoundation\File\File`.
pub const FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\File";
/// `Symfony\Component\HttpFoundation\File\UploadedFile`.
pub const UPLOADED_FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\UploadedFile";

const ASSERT: &str = "Symfony\\Component\\Validator\\Constraints\\";

/// `$name::class` of a class of the test file.
pub fn class(name: &str) -> String {
    format!("{NAMESPACE}{name}")
}

/// A method body: `$this` and the arguments.
type Body = Arc<dyn Fn(&Declared, &[Value]) -> Result<Value, Thrown> + Send + Sync>;

/// A declared class.
struct Model {
    info: ClassInfo,
    promoted: Vec<String>,
    bodies: HashMap<String, Body>,
}

/// An object of a declared class.
pub struct Declared {
    model: Arc<Model>,
    store: PropertyStore,
}

impl fmt::Debug for Declared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Declared")
            .field("class", &self.model.info.name)
            .field("properties", &self.store.to_array())
            .finish()
    }
}

impl PhpObject for Declared {
    fn class(&self) -> &str {
        &self.model.info.name
    }

    /// The properties as `(array)` names them.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        for (key, value) in self.store.to_array().iter() {
            let name = String::from_utf8_lossy(&key.bytes()).into_owned();
            let declared = self.model.info.get_property(&name);
            let key = match declared.map(|p| (p.visibility, p.class.as_str())) {
                Some((Visibility::Private, class)) => format!("\0{class}\0{name}"),
                Some((Visibility::Protected, _)) => format!("\0*\0{name}"),
                _ => name,
            };
            properties.insert(key, value.clone());
        }
        properties
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.model.info)
    }

    fn instance_of(&self, class: &str) -> bool {
        self.model.info.is_a(class)
    }

    fn methods(&self) -> Vec<String> {
        self.model
            .info
            .methods
            .iter()
            .map(|m| m.name.clone())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let body = self.model.bodies.get(&name.to_ascii_lowercase())?;
        Some(body(self, arguments))
    }
}

/// A class being declared.
struct Builder {
    info: ClassInfo,
    promoted: Vec<String>,
    constructor: Vec<ParameterInfo>,
    attributes: ClassAttributes,
    bodies: HashMap<String, Body>,
    doc_comments: Vec<(String, String)>,
}

fn property(class: &str, visibility: Visibility, ty: &str, name: &str) -> PropertyInfo {
    let mut property = PropertyInfo::new(name).visibility(visibility).typed(ty);
    class.clone_into(&mut property.class);
    property
}

impl Builder {
    fn new(name: &str) -> Self {
        Self {
            info: ClassInfo::new(&class(name)),
            promoted: Vec::new(),
            constructor: Vec::new(),
            attributes: ClassAttributes::default(),
            bodies: HashMap::new(),
            doc_comments: Vec::new(),
        }
    }

    fn extends(mut self, parent: &Model) -> Self {
        self.info = self.info.extends(&parent.info);
        self.promoted.clone_from(&parent.promoted);
        self.constructor = parent
            .info
            .constructor()
            .map_or_else(Vec::new, |c| c.parameters.clone());
        for (name, body) in &parent.bodies {
            self.bodies.insert(name.clone(), body.clone());
        }
        self
    }

    /// `public $ty $name [= $default];` with its attributes.
    fn property(
        mut self,
        ty: &str,
        name: &str,
        default: Option<Value>,
        attributes: Vec<Attribute>,
    ) -> Self {
        let mut property = property(&self.info.name, Visibility::Public, ty, name);
        if let Some(default) = default {
            property = property.default_value(default);
        }
        self.info = self.info.property(property);
        if !attributes.is_empty() {
            self.attributes
                .properties
                .push((name.to_owned(), attributes));
        }
        self
    }

    /// `public $name;`.
    fn untyped(mut self, name: &str) -> Self {
        let mut property = PropertyInfo::new(name).default_value(Value::Null);
        self.info.name.clone_into(&mut property.class);
        self.info = self.info.property(property);
        self
    }

    /// The doc comment of the property `name`.
    fn doc_comment(mut self, name: &str, comment: &str) -> Self {
        self.doc_comments
            .push((name.to_owned(), comment.to_owned()));
        self
    }

    /// `public function $method($class $item): void`: `body` gets the
    /// object's `$property` list and the item.
    fn mutator(
        mut self,
        method: &str,
        parameter: ParameterInfo,
        property: &str,
        body: fn(&mut PhpArray, Value),
    ) -> Self {
        self.info = self
            .info
            .method(MethodInfo::new(method).parameter(parameter).returns("void"));
        let property = property.to_owned();
        self.bodies.insert(
            method.to_ascii_lowercase(),
            Arc::new(move |this: &Declared, arguments: &[Value]| {
                if let (Some(Value::Array(mut list)), Some(item)) =
                    (this.store.get(&property), arguments.first())
                {
                    body(&mut list, item.clone());
                    this.store.set(&property, Value::Array(list));
                }
                Ok(Value::Null)
            }),
        );
        self
    }

    /// A promoted constructor parameter (`public readonly $ty $name` or
    /// `private $ty $name`), with its default and attributes.
    fn promoted(
        mut self,
        visibility: Visibility,
        readonly: bool,
        ty: &str,
        name: &str,
        default: Option<Value>,
        attributes: Vec<Attribute>,
    ) -> Self {
        let mut property = property(&self.info.name, visibility, ty, name);
        if readonly {
            property.kind = PropertyKind::Readonly;
        }
        self.info = self.info.property(property);
        if !attributes.is_empty() {
            self.attributes
                .properties
                .push((name.to_owned(), attributes));
        }
        self.promoted.push(name.to_owned());
        let mut parameter = ParameterInfo::new(name).typed(ty);
        if let Some(default) = default {
            parameter = parameter.optional(default);
        }
        self.constructor.push(parameter);
        self
    }

    /// `public function $method(): $ty { return $this->$property; }`.
    fn getter(mut self, method: &str, ty: &str, property: &str) -> Self {
        self.info = self.info.method(MethodInfo::new(method).returns(ty));
        let property = property.to_owned();
        self.bodies.insert(
            method.to_ascii_lowercase(),
            Arc::new(move |this: &Declared, _: &[Value]| {
                Ok(this.store.get(&property).unwrap_or(Value::Null))
            }),
        );
        self
    }

    /// Declares the class: the constructor assigns the promoted
    /// parameters.
    fn declare(mut self) -> Arc<Model> {
        if !self.constructor.is_empty() {
            let mut constructor = MethodInfo::new("__construct");
            for parameter in &self.constructor {
                constructor = constructor.parameter(parameter.clone());
            }
            self.info = self.info.method(constructor);
            let parameters = self.constructor.clone();
            self.bodies.insert(
                "__construct".to_owned(),
                Arc::new(move |this: &Declared, arguments: &[Value]| {
                    for (index, parameter) in parameters.iter().enumerate() {
                        let value = arguments
                            .get(index)
                            .cloned()
                            .or_else(|| parameter.default.clone());
                        if let Some(value) = value {
                            this.store.set(&parameter.name, value);
                        }
                    }
                    Ok(Value::Null)
                }),
            );
        }
        let model = Arc::new(Model {
            info: self.info,
            promoted: self.promoted,
            bodies: self.bodies,
        });
        let source = ClassSource {
            promoted_properties: model.promoted.clone(),
            property_doc_comments: self.doc_comments,
            ..ClassSource::default()
        };
        class_table::declare_with_source(model.info.clone(), ClassKind::Class, source);
        attribute::declare(&model.info.name, self.attributes);
        let make = model.clone();
        symfony_serializer::php::register_class(
            &model.info.name,
            Arc::new(move || {
                Arc::new(Declared {
                    model: make.clone(),
                    store: PropertyStore::new(&make.info),
                }) as Object
            }),
        );
        model
    }
}

fn constraint(name: &str) -> Attribute {
    Attribute::new(&format!("{ASSERT}{name}"))
}

/// `RequestPayloadWithTypedUploads`, `RequestPayloadProfile` and
/// `RequestPayloadWithLooseUploads`.
fn declare_uploads() {
    let nullable = |class: &str| format!("?{class}");
    let uploaded_file = nullable(UPLOADED_FILE);
    let null = || Some(Value::Null);

    Builder::new("RequestPayloadProfile")
        .property("string", "name", Some(Value::string("")), vec![])
        .property(&uploaded_file, "avatar", null(), vec![])
        .declare();

    Builder::new("RequestPayloadWithTypedUploads")
        .property("string", "title", Some(Value::string("")), vec![])
        .property("?SplFileInfo", "document", null(), vec![])
        .property(&nullable(FILE), "attachment", null(), vec![])
        .property(
            "array",
            "images",
            Some(Value::Array(PhpArray::new())),
            vec![],
        )
        .doc_comment("images", &format!("/** @var list<\\{UPLOADED_FILE}> */"))
        .property(
            &nullable(&class("RequestPayloadProfile")),
            "profile",
            null(),
            vec![],
        )
        .property(&uploaded_file, "coverImage", null(), vec![])
        .promoted(
            Visibility::Public,
            false,
            &uploaded_file,
            "avatar",
            null(),
            vec![],
        )
        .declare();

    Builder::new("RequestPayloadWithLooseUploads")
        .property("string", "title", Some(Value::string("")), vec![])
        .property("mixed", "nickname", null(), vec![])
        .untyped("untyped")
        .property("array", "tags", Some(Value::Array(PhpArray::new())), vec![])
        .property("?object", "anything", null(), vec![])
        .property(
            "mixed",
            "label",
            null(),
            vec![constraint("Length").named("max", Argument::Value(Value::Int(3)))],
        )
        .property("?SplFileObject", "scan", null(), vec![])
        .declare();
}

/// Declares the classes once.
#[expect(clippy::too_many_lines, reason = "one declaration per class")]
pub fn declare() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        let mut file = ClassInfo::new(FILE);
        file.parents = vec!["SplFileInfo".to_owned()];
        file.interfaces = vec!["Stringable".to_owned()];
        class_table::declare(file, ClassKind::Class);
        let mut uploaded_file = ClassInfo::new(UPLOADED_FILE);
        uploaded_file.parents = vec![FILE.to_owned(), "SplFileInfo".to_owned()];
        uploaded_file.interfaces = vec!["Stringable".to_owned()];
        class_table::declare(uploaded_file, ClassKind::Class);

        // class RequestPayload { #[Assert\Length(min: 10, groups:
        // ['strict'])] public string $title; public function
        // __construct(public readonly float $price) {} }
        let request_payload = Builder::new("RequestPayload")
            .property(
                "string",
                "title",
                None,
                vec![
                    constraint("Length")
                        .named("min", Argument::Value(Value::Int(10)))
                        .named(
                            "groups",
                            Argument::Array(vec![(
                                Key::Int(0),
                                Argument::Value(Value::string("strict")),
                            )]),
                        ),
                ],
            )
            .promoted(Visibility::Public, true, "float", "price", None, vec![])
            .declare();

        // class RequestPayloadWithFile extends RequestPayload { public
        // ?UploadedFile $image = null; }
        Builder::new("RequestPayloadWithFile")
            .extends(&request_payload)
            .property(
                &format!("?{UPLOADED_FILE}"),
                "image",
                Some(Value::Null),
                vec![],
            )
            .declare();

        Builder::new("RequestPayloadWithFileAndScalars")
            .property(
                &format!("?{UPLOADED_FILE}"),
                "image",
                Some(Value::Null),
                vec![],
            )
            .property("int", "skuNumber", Some(Value::Int(0)), vec![])
            .property("bool", "published", Some(Value::Bool(false)), vec![])
            .declare();

        Builder::new("QueryPayload")
            .promoted(Visibility::Public, true, "float", "page", None, vec![])
            .declare();

        Builder::new("NestedQueryPayload")
            .promoted(Visibility::Public, true, "int", "poo", None, vec![])
            .declare();

        Builder::new("QueryPayloadWithStringProperty")
            .promoted(Visibility::Public, true, "string", "foo", None, vec![])
            .declare();

        Builder::new("User")
            .promoted(
                Visibility::Private,
                false,
                "string",
                "email",
                None,
                vec![constraint("NotBlank"), constraint("Email")],
            )
            .promoted(
                Visibility::Private,
                false,
                "string",
                "password",
                None,
                vec![constraint("NotBlank")],
            )
            .getter("getEmail", "string", "email")
            .getter("getPassword", "string", "password")
            .declare();

        Builder::new("UserList")
            .property(
                "array",
                "users",
                Some(Value::Array(PhpArray::new())),
                vec![],
            )
            .mutator(
                "addUser",
                ParameterInfo::new("user").typed(&class("User")),
                "users",
                |users, user| {
                    users.push(user).unwrap();
                },
            )
            .mutator(
                "removeUser",
                ParameterInfo::new("user").typed(&class("User")),
                "users",
                |_, _| {},
            )
            .declare();
        declare_uploads();

        symfony_serializer::php::register_enum(
            &class("RequestMethod"),
            &[
                ("GET".to_owned(), Some(Value::string("GET"))),
                ("POST".to_owned(), Some(Value::string("POST"))),
            ],
            &[],
        );
        Builder::new("RequestPayloadWithBackedEnum")
            .promoted(
                Visibility::Public,
                true,
                &class("RequestMethod"),
                "method",
                None,
                vec![],
            )
            .declare();

        Builder::new("ObjectWithBoolArgument")
            .promoted(
                Visibility::Public,
                true,
                "?bool",
                "value",
                Some(Value::Null),
                vec![],
            )
            .declare();

        Builder::new("FormPayloadWithBool")
            .promoted(Visibility::Public, true, "bool", "active", None, vec![])
            .declare();
    });
}

/// `new $name(...$arguments)` of a class of the test file.
pub fn new(name: &str, arguments: &[Value]) -> Value {
    declare();
    let object = symfony_serializer::php::new_instance_args(
        &class(name),
        &PhpArray::list(arguments.iter().cloned()),
    )
    .unwrap_or_else(|e| panic!("new {name}: {e:?}"));
    Value::Object(object)
}

/// `$object->$name` (`null` when unset or not an object).
pub fn get(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .and_then(|o| o.property_store())
        .and_then(|s| s.get(name))
        .unwrap_or(Value::Null)
}

/// `$object->$name = $value`.
pub fn set(object: &Value, name: &str, value: Value) {
    if let Some(store) = object.as_object().and_then(|o| o.property_store()) {
        store.set(name, value);
    }
}
