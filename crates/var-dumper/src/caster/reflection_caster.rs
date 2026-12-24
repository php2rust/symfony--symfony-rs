//! Port of Symfony\Component\VarDumper\Caster\ReflectionCaster.php:
//! `castClosure()` for the closures of [`reflection::ClosureObject`] and
//! the casters of the `Reflection*` objects of
//! [`crate::reflection_objects`].
//!
//! A closure has no `use` variables (PHP references do not exist in
//! php-value) and no attributes. Any other `\Closure` value keeps the
//! empty cast of `Caster::castObject()`. `castReflectionGenerator()` is
//! not ported: there are no PHP generators.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/ReflectionCaster.php

use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};

use super::caster::Caster;
use super::exception_caster::signature;
use super::{class_stub, cut_stub, enum_stub, link_stub};
use crate::cloner::stub::Stub;
use crate::reflection::ClosureObject;
use crate::reflection_objects::modifier_names;

/// `ReflectionCaster::unsetClosureFileInfo()`: a closure without its
/// `file` and `line`.
pub fn unset_closure_file_info(mut a: PhpArray) -> PhpArray {
    for name in ["file", "line"] {
        a.remove(&Key::from_bytes(
            format!("{}{name}", Caster::PREFIX_VIRTUAL).as_bytes(),
        ));
    }
    a
}

/// `ReflectionCaster::UNSET_CLOSURE_FILE_INFO`.
pub fn unset_closure_file_info_casters() -> Vec<(String, crate::cloner::abstract_cloner::CasterFn)>
{
    vec![(
        "Closure".to_owned(),
        crate::cloner::abstract_cloner::caster(|_, a, _, _, _| Ok(unset_closure_file_info(a))),
    )]
}

/// `ReflectionCaster::castClosure()`. `a` is returned as it is for a
/// value that is not a [`ClosureObject`].
pub fn cast_closure(c: &Value, mut a: PhpArray, stub: &mut Stub, filter: i64) -> PhpArray {
    let Some(closure) = c
        .as_object()
        .and_then(|o| o.downcast_ref::<ClosureObject>())
    else {
        return a;
    };
    let prefix = Caster::PREFIX_VIRTUAL;
    let function = &closure.function;

    // castFunctionAbstract(): returnsReference, returnType, class
    if function.info.returns_reference {
        a.insert(
            format!("{prefix}returnsReference").as_str(),
            Value::Bool(true),
        );
    }
    if let Some(ty) = &function.info.return_type {
        let name = ty.name().map_or_else(|| ty.to_string(), str::to_owned);
        let shown = if ty.name().is_some() && ty.allows_null() && name != "mixed" && name != "null"
        {
            format!("?{name}")
        } else {
            name
        };
        a.insert(
            format!("{prefix}returnType").as_str(),
            class_stub::new(&shown).to_value(),
        );
    }
    if let Some(class) = &closure.called_class {
        a.insert(
            format!("{prefix}class").as_str(),
            class_stub::new(class).to_value(),
        );
    }

    if let Some(this) = &closure.this {
        a.insert(
            format!("{prefix}this").as_str(),
            cut_stub::new(this).to_value(),
        );
    }

    // castClosure(): a named function is shown as its name.
    if let Some(name) = &closure.name {
        let class_key = Key::from(format!("{prefix}class").as_str());
        stub.class = Value::from(
            closure
                .called_class
                .as_ref()
                .filter(|_| a.contains_key(&class_key))
                .map_or_else(|| name.clone(), |class| format!("{class}::{name}"))
                .as_str(),
        );
        a.remove(&class_key);
    }

    // $stub->class .= self::getSignature($a);
    let class = stub
        .class
        .to_php_string()
        .map_or_default(|c| c.to_string_lossy().into_owned());
    stub.class = Value::from(format!("{class}{}", signature(function)).as_str());

    let location = function.location.as_ref();
    if let Some(location) = location {
        stub.attr.insert(
            "file",
            Value::from(String::from_utf8_lossy(&location.file).as_ref()),
        );
        stub.attr.insert("line", Value::Int(location.line));
    }

    if filter & Caster::EXCLUDE_VERBOSE != 0 {
        stub.cut += i64::from(location.is_some()) * 2 + i64::try_from(a.len()).unwrap_or(0);

        return PhpArray::new();
    }

    if let Some(location) = location {
        a.insert(
            format!("{prefix}file").as_str(),
            link_stub::new(&location.file, location.line, None).to_value(),
        );
        a.insert(
            format!("{prefix}line").as_str(),
            Value::from(format!("{} to {}", location.line, closure.end_line).as_str()),
        );
    }

    a
}

/// `ReflectionCaster::EXTRA_MAP` (`isDisabled` is skipped by `addMap()`).
const EXTRA_MAP: [(&str, &str); 8] = [
    ("docComment", "getDocComment"),
    ("extension", "getExtensionName"),
    ("isDeprecated", "isDeprecated"),
    ("isInternal", "isInternal"),
    ("isUserDefined", "isUserDefined"),
    ("isGenerator", "isGenerator"),
    ("isVariadic", "isVariadic"),
    ("isDisabled", "isDisabled"),
];

fn virtual_key(name: &str) -> Key {
    Key::from(format!("{}{name}", Caster::PREFIX_VIRTUAL).as_str())
}

fn object(c: &Value) -> Result<&Object, Thrown> {
    c.as_object()
        .ok_or_else(|| Thrown::new("TypeError", "ReflectionCaster casts objects", 0))
}

/// `$c->$method()`; a missing method is PHP's `Error`.
fn call(o: &Object, method: &str) -> Result<Value, Thrown> {
    o.call_method(method, &[]).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", o.class()),
            0,
        ))
    })
}

fn has_method(o: &Object, method: &str) -> bool {
    o.methods().iter().any(|m| m.eq_ignore_ascii_case(method))
}

/// `$value->name` of a `\Reflector`.
fn reflector_name(value: &Value) -> Option<Value> {
    let o = value.as_object()?;
    if !o.instance_of("Reflector") {
        return None;
    }
    o.properties().get(&Key::from("name")).cloned()
}

/// `addMap()`: each method that exists and returns neither false nor
/// null, a `\Reflector` as its name.
fn add_map(a: &mut PhpArray, c: &Object, map: &[(&str, &str)], prefix: &str) -> Result<(), Thrown> {
    for (key, method) in map {
        if *key == "isDisabled" || !has_method(c, method) {
            continue;
        }
        let value = call(c, method)?;
        if matches!(value, Value::Null | Value::Bool(false)) {
            continue;
        }
        let value = reflector_name(&value).unwrap_or(value);
        a.insert(Key::from(format!("{prefix}{key}").as_str()), value);
    }
    Ok(())
}

/// `addAttributes()`.
fn add_attributes(a: &mut PhpArray, c: &Object) -> Result<(), Thrown> {
    let Value::Array(attributes) = call(c, "getAttributes")? else {
        return Ok(());
    };
    if attributes.is_empty() {
        return Ok(());
    }
    let key = virtual_key("attributes");
    let mut list = match a.get(&key) {
        Some(Value::Array(list)) => list.clone(),
        _ => PhpArray::new(),
    };
    for (_, attribute) in attributes.iter() {
        let _ = list.push(attribute.clone());
    }
    a.insert(key, Value::Array(list));
    Ok(())
}

/// `addExtra()`: the file and lines, then `EXTRA_MAP`, as an `EnumStub`.
fn add_extra(a: &mut PhpArray, c: &Object) -> Result<(), Thrown> {
    let key = virtual_key("extra");
    let mut x = PhpArray::new();
    if has_method(c, "getFileName") {
        let file = call(c, "getFileName")?;
        if file.is_truthy() {
            let start = call(c, "getStartLine")?;
            let end = call(c, "getEndLine")?;
            let file = file.to_php_string().unwrap_or_default();
            x.insert(
                "file",
                link_stub::new(file.as_bytes(), to_int(&start), None).to_value(),
            );
            x.insert(
                "line",
                Value::from(format!("{} to {}", to_int(&start), to_int(&end)).as_str()),
            );
        }
    }
    add_map(&mut x, c, &EXTRA_MAP, "")?;
    if !x.is_empty() {
        a.insert(key, enum_stub::new(x, true).to_value());
    }
    Ok(())
}

fn modifiers(c: &Object) -> Result<String, Thrown> {
    Ok(modifier_names(to_int(&call(c, "getModifiers")?)).join(" "))
}

/// `castType()`.
///
/// # Errors
///
/// What a method of the type threw.
pub fn cast_type(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let c = object(c)?;
    if c.instance_of("ReflectionNamedType") {
        for (key, value) in [
            ("name", call(c, "getName")?),
            ("allowsNull", call(c, "allowsNull")?),
            ("isBuiltin", call(c, "isBuiltin")?),
        ] {
            let key = virtual_key(key);
            if !a.contains_key(&key) {
                a.insert(key, value);
            }
        }
    } else if c.instance_of("ReflectionUnionType") || c.instance_of("ReflectionIntersectionType") {
        a.insert(virtual_key("allowsNull"), call(c, "allowsNull")?);
        add_map(&mut a, c, &[("types", "getTypes")], Caster::PREFIX_VIRTUAL)?;
    } else {
        a.insert(virtual_key("allowsNull"), call(c, "allowsNull")?);
    }
    Ok(a)
}

/// `castAttribute()`.
///
/// # Errors
///
/// What `getArguments()` threw.
pub fn cast_attribute(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    add_map(
        &mut a,
        object(c)?,
        &[("arguments", "getArguments")],
        Caster::PREFIX_VIRTUAL,
    )?;
    Ok(a)
}

/// `castClass()`.
///
/// # Errors
///
/// What a method of the class threw.
pub fn cast_class(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    is_nested: bool,
    filter: i64,
) -> Result<PhpArray, Thrown> {
    let c = object(c)?;
    let names = modifiers(c)?;
    if !names.is_empty() {
        a.insert(virtual_key("modifiers"), Value::from(names.as_str()));
    }
    add_map(
        &mut a,
        c,
        &[
            ("extends", "getParentClass"),
            ("implements", "getInterfaceNames"),
            ("constants", "getReflectionConstants"),
        ],
        Caster::PREFIX_VIRTUAL,
    )?;
    for (list, method) in [("properties", "getProperties"), ("methods", "getMethods")] {
        let Value::Array(members) = call(c, method)? else {
            continue;
        };
        let mut map = PhpArray::new();
        for (_, member) in members.iter() {
            if let Some(name) = member
                .as_object()
                .and_then(|m| m.properties().get(&Key::from("name")).cloned())
                .and_then(|n| Key::from_value(&n))
            {
                map.insert(name, member.clone());
            }
        }
        if !map.is_empty() {
            a.insert(virtual_key(list), Value::Array(map));
        }
    }
    add_attributes(&mut a, c)?;
    if filter & Caster::EXCLUDE_VERBOSE == 0 && !is_nested {
        add_extra(&mut a, c)?;
    }
    Ok(a)
}

/// `castFunctionAbstract()` for a `ReflectionFunctionAbstract` object.
///
/// # Errors
///
/// What a method of the function threw.
pub fn cast_function_abstract(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    is_nested: bool,
    filter: i64,
) -> Result<PhpArray, Thrown> {
    let c = object(c)?;
    add_map(
        &mut a,
        c,
        &[
            ("returnsReference", "returnsReference"),
            ("returnType", "getReturnType"),
            ("class", "getClosureCalledClass"),
            ("this", "getClosureThis"),
        ],
        Caster::PREFIX_VIRTUAL,
    )?;

    let return_type = virtual_key("returnType");
    if let Some(Value::Object(ty)) = a.get(&return_type).cloned() {
        let named = ty.instance_of("ReflectionNamedType");
        let v = if named {
            call(&ty, "getName")?
        } else {
            Value::String(ty.to_php_string().unwrap_or_default())
        };
        let v = v
            .to_php_string()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let shown = if named && call(&ty, "allowsNull")?.is_truthy() && v != "mixed" && v != "null"
        {
            format!("?{v}")
        } else {
            v
        };
        a.insert(return_type, class_stub::new(&shown).to_value());
    }
    let class = virtual_key("class");
    if let Some(value) = a.get(&class).cloned() {
        let name = value.to_php_string().unwrap_or_default();
        a.insert(class, class_stub::new(&name.to_string_lossy()).to_value());
    }
    let this = virtual_key("this");
    if let Some(value) = a.get(&this).cloned() {
        a.insert(this, cut_stub::new(&value).to_value());
    }

    if let Value::Array(parameters) = call(c, "getParameters")? {
        let mut map = PhpArray::new();
        for (_, parameter) in parameters.iter() {
            let Some(p) = parameter.as_object() else {
                continue;
            };
            let name = call(p, "getName")?.to_php_string().unwrap_or_default();
            let mut k = format!("${}", name.to_string_lossy());
            if call(p, "isVariadic")?.is_truthy() {
                k = format!("...{k}");
            }
            if call(p, "isPassedByReference")?.is_truthy() {
                k = format!("&{k}");
            }
            map.insert(k.as_str(), parameter.clone());
        }
        if !map.is_empty() {
            a.insert(
                virtual_key("parameters"),
                enum_stub::new(map, true).to_value(),
            );
        }
    }

    add_attributes(&mut a, c)?;

    if filter & Caster::EXCLUDE_VERBOSE == 0 && !is_nested {
        add_extra(&mut a, c)?;
    }
    Ok(a)
}

/// `castClassConstant()`.
///
/// # Errors
///
/// What a method of the constant threw.
pub fn cast_class_constant(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let c = object(c)?;
    a.insert(
        virtual_key("modifiers"),
        Value::from(modifiers(c)?.as_str()),
    );
    a.insert(virtual_key("value"), call(c, "getValue")?);
    add_attributes(&mut a, c)?;
    Ok(a)
}

/// `castMethod()`.
///
/// # Errors
///
/// What `getModifiers()` threw.
pub fn cast_method(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let c = object(c)?;
    a.insert(
        virtual_key("modifiers"),
        Value::from(modifiers(c)?.as_str()),
    );
    Ok(a)
}

/// `castParameter()`.
///
/// # Errors
///
/// What a method of the parameter threw (not the `ReflectionException`
/// of `getDefaultValue()`).
pub fn cast_parameter(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let c = object(c)?;
    add_map(
        &mut a,
        c,
        &[
            ("position", "getPosition"),
            ("isVariadic", "isVariadic"),
            ("byReference", "isPassedByReference"),
            ("allowsNull", "allowsNull"),
        ],
        Caster::PREFIX_VIRTUAL,
    )?;
    add_attributes(&mut a, c)?;

    let type_hint = virtual_key("typeHint");
    if let Value::Object(ty) = call(c, "getType")? {
        let v = if ty.instance_of("ReflectionNamedType") {
            call(&ty, "getName")?.to_php_string().unwrap_or_default()
        } else {
            ty.to_php_string().unwrap_or_default()
        };
        a.insert(
            type_hint.clone(),
            class_stub::new(&v.to_string_lossy()).to_value(),
        );
    }
    let allows_null = virtual_key("allowsNull");
    if !a.contains_key(&type_hint) {
        a.remove(&allows_null);
    }

    if call(c, "isOptional")?.is_truthy() {
        match call(c, "getDefaultValue") {
            Ok(v) => {
                let is_null = v.is_null();
                a.insert(virtual_key("default"), v);
                if is_null {
                    a.remove(&allows_null);
                }
            }
            Err(e) if e.class == "ReflectionException" => {}
            Err(e) => return Err(e),
        }
    }
    Ok(a)
}

/// `castProperty()`.
///
/// # Errors
///
/// What a method of the property threw.
pub fn cast_property(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let c = object(c)?;
    a.insert(
        virtual_key("modifiers"),
        Value::from(modifiers(c)?.as_str()),
    );
    add_attributes(&mut a, c)?;
    add_extra(&mut a, c)?;
    Ok(a)
}
