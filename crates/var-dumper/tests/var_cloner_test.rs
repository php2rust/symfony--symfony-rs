//! Port of Symfony\Component\VarDumper\Tests\Cloner\VarClonerTest.php.
//!
//! The expected `print_r()` texts are upstream's. `testAddCaster` needs the
//! `CliDumper` and `DateCaster`, `testJsonCast` PHP's `var_dump()` of objects,
//! and `testPhp74` PHP references; they are not ported here.
//!
//! Upstream: symfony/var-dumper Tests/Cloner/VarClonerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{EnumCase, StdClass};
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_var_dumper::{VarCloner, caster, reflection};

use crate::common::{Fixture, assert_string_matches_format, print_r};

fn s(text: &str) -> Value {
    Value::from(text)
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

#[test]
fn testMaxIntBoundary() {
    let mut data = PhpArray::new();
    data.insert(i64::MAX, Value::Int(123));

    let clone = VarCloner::default().clone_var_filtered(&Value::Array(data), 0);

    let expected = String::from_utf8(MAX_INT_BOUNDARY.as_bytes().to_vec())
        .unwrap()
        .replace("%s", &i64::MAX.to_string());
    assert_eq!(
        String::from_utf8_lossy(&print_r(&clone.to_value())),
        expected
    );
}

const MAX_INT_BOUNDARY: &str = concat!(
    "Symfony\\Component\\VarDumper\\Cloner\\Data Object\n",
    "(\n",
    "    [data:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => Array\n",
    "        (\n",
    "            [0] => Array\n",
    "                (\n",
    "                    [0] => Array\n",
    "                        (\n",
    "                            [1] => 1\n",
    "                        )\n",
    "\n",
    "                )\n",
    "\n",
    "            [1] => Array\n",
    "                (\n",
    "                    [%s] => 123\n",
    "                )\n",
    "\n",
    "        )\n",
    "\n",
    "    [position:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 0\n",
    "    [key:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 0\n",
    "    [maxDepth:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 20\n",
    "    [maxItemsPerDepth:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => -1\n",
    "    [useRefHandles:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => -1\n",
    "    [context:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => Array\n",
    "        (\n",
    "        )\n",
    "\n",
    ")\n",
);

#[test]
fn testClone() {
    let var = |v: &str| {
        let mut p = PhpArray::new();
        p.insert("var", s(v));
        StdClass::object(p)
    };
    let mut json = PhpArray::new();
    json.insert(Key::from_bytes(b"1"), var("val"));
    json.insert(Key::from_bytes(b"2"), var("val"));
    let json = StdClass::object(json);

    let clone = VarCloner::default().clone_var_filtered(&json, 0);

    assert_string_matches_format(CLONE.as_bytes(), &print_r(&clone.to_value()));
}

const CLONE: &str = concat!(
    "Symfony\\Component\\VarDumper\\Cloner\\Data Object\n",
    "(\n",
    "    [data:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => Array\n",
    "        (\n",
    "            [0] => Array\n",
    "                (\n",
    "                    [0] => Symfony\\Component\\VarDumper\\Cloner\\Stub Object\n",
    "                        (\n",
    "                            [type] => 4\n",
    "                            [class] => stdClass\n",
    "                            [value] => \n",
    "                            [cut] => 0\n",
    "                            [handle] => %i\n",
    "                            [refCount] => 0\n",
    "                            [position] => 1\n",
    "                            [attr] => Array\n",
    "                                (\n",
    "                                )\n",
    "\n",
    "                        )\n",
    "\n",
    "                )\n",
    "\n",
    "            [1] => Array\n",
    "                (\n",
    "                    [\0+\01] => Symfony\\Component\\VarDumper\\Cloner\\Stub Object\n",
    "                        (\n",
    "                            [type] => 4\n",
    "                            [class] => stdClass\n",
    "                            [value] => \n",
    "                            [cut] => 0\n",
    "                            [handle] => %i\n",
    "                            [refCount] => 0\n",
    "                            [position] => 2\n",
    "                            [attr] => Array\n",
    "                                (\n",
    "                                )\n",
    "\n",
    "                        )\n",
    "\n",
    "                    [\0+\02] => Symfony\\Component\\VarDumper\\Cloner\\Stub Object\n",
    "                        (\n",
    "                            [type] => 4\n",
    "                            [class] => stdClass\n",
    "                            [value] => \n",
    "                            [cut] => 0\n",
    "                            [handle] => %i\n",
    "                            [refCount] => 0\n",
    "                            [position] => 3\n",
    "                            [attr] => Array\n",
    "                                (\n",
    "                                )\n",
    "\n",
    "                        )\n",
    "\n",
    "                )\n",
    "\n",
    "            [2] => Array\n",
    "                (\n",
    "                    [\0+\0var] => val\n",
    "                )\n",
    "\n",
    "            [3] => Array\n",
    "                (\n",
    "                    [\0+\0var] => val\n",
    "                )\n",
    "\n",
    "        )\n",
    "\n",
    "    [position:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 0\n",
    "    [key:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 0\n",
    "    [maxDepth:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 20\n",
    "    [maxItemsPerDepth:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => -1\n",
    "    [useRefHandles:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => -1\n",
    "    [context:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => Array\n",
    "        (\n",
    "        )\n",
    "\n",
    ")\n",
);

#[test]
fn testLimits() {
    // Level 0:
    let mut level3 = PhpArray::new();
    level3.insert(999, s("Level 3 Item 4"));
    level3.insert(1000, s("Level 3 Item 5"));
    level3.insert(1001, s("Level 3 Item 6"));
    let data = list([
        // Level 1:
        list([
            // Level 2:
            list([
                // Level 3:
                s("Level 3 Item 0"),
                s("Level 3 Item 1"),
                s("Level 3 Item 2"),
                s("Level 3 Item 3"),
            ]),
            Value::Array(level3),
            list([s("Level 3 Item 7")]),
        ]),
        list([list([s("Level 3 Item 8")]), s("Level 2 Item 0")]),
        list([s("Level 2 Item 1")]),
        s("Level 1 Item 0"),
        list([
            // Test setMaxString:
            s("ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
            s("SHORT"),
        ]),
    ]);

    let mut cloner = VarCloner::default();
    cloner.set_min_depth(2);
    cloner.set_max_items(5);
    cloner.set_max_string(20);
    let clone = cloner.clone_var_filtered(&data, 0);

    assert_string_matches_format(LIMITS.as_bytes(), &print_r(&clone.to_value()));
}

const LIMITS: &str = concat!(
    "Symfony\\Component\\VarDumper\\Cloner\\Data Object\n",
    "(\n",
    "    [data:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => Array\n",
    "        (\n",
    "            [0] => Array\n",
    "                (\n",
    "                    [0] => Array\n",
    "                        (\n",
    "                            [2] => 1\n",
    "                        )\n",
    "\n",
    "                )\n",
    "\n",
    "            [1] => Array\n",
    "                (\n",
    "                    [0] => Array\n",
    "                        (\n",
    "                            [2] => 2\n",
    "                        )\n",
    "\n",
    "                    [1] => Array\n",
    "                        (\n",
    "                            [2] => 3\n",
    "                        )\n",
    "\n",
    "                    [2] => Array\n",
    "                        (\n",
    "                            [2] => 4\n",
    "                        )\n",
    "\n",
    "                    [3] => Level 1 Item 0\n",
    "                    [4] => Array\n",
    "                        (\n",
    "                            [2] => 5\n",
    "                        )\n",
    "\n",
    "                )\n",
    "\n",
    "            [2] => Array\n",
    "                (\n",
    "                    [0] => Array\n",
    "                        (\n",
    "                            [2] => 6\n",
    "                        )\n",
    "\n",
    "                    [1] => Array\n",
    "                        (\n",
    "                            [0] => 2\n",
    "                            [1] => 7\n",
    "                        )\n",
    "\n",
    "                    [2] => Array\n",
    "                        (\n",
    "                            [0] => 1\n",
    "                            [2] => 0\n",
    "                        )\n",
    "\n",
    "                )\n",
    "\n",
    "            [3] => Array\n",
    "                (\n",
    "                    [0] => Array\n",
    "                        (\n",
    "                            [0] => 1\n",
    "                            [2] => 0\n",
    "                        )\n",
    "\n",
    "                    [1] => Level 2 Item 0\n",
    "                )\n",
    "\n",
    "            [4] => Array\n",
    "                (\n",
    "                    [0] => Level 2 Item 1\n",
    "                )\n",
    "\n",
    "            [5] => Array\n",
    "                (\n",
    "                    [0] => Symfony\\Component\\VarDumper\\Cloner\\Stub Object\n",
    "                        (\n",
    "                            [type] => 2\n",
    "                            [class] => 2\n",
    "                            [value] => ABCDEFGHIJKLMNOPQRST\n",
    "                            [cut] => 6\n",
    "                            [handle] => 0\n",
    "                            [refCount] => 0\n",
    "                            [position] => 0\n",
    "                            [attr] => Array\n",
    "                                (\n",
    "                                )\n",
    "\n",
    "                        )\n",
    "\n",
    "                    [1] => SHORT\n",
    "                )\n",
    "\n",
    "            [6] => Array\n",
    "                (\n",
    "                    [0] => Level 3 Item 0\n",
    "                    [1] => Level 3 Item 1\n",
    "                    [2] => Level 3 Item 2\n",
    "                    [3] => Level 3 Item 3\n",
    "                )\n",
    "\n",
    "            [7] => Array\n",
    "                (\n",
    "                    [999] => Level 3 Item 4\n",
    "                )\n",
    "\n",
    "        )\n",
    "\n",
    "    [position:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 0\n",
    "    [key:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 0\n",
    "    [maxDepth:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 20\n",
    "    [maxItemsPerDepth:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => -1\n",
    "    [useRefHandles:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => -1\n",
    "    [context:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => Array\n",
    "        (\n",
    "        )\n",
    "\n",
    ")\n",
);

const TEST_CLASS: &str = "Symfony\\Component\\VarDumper\\Tests\\Cloner\\VarClonerTest";

#[test]
fn testCaster() {
    reflection::register_class(TEST_CLASS, b"/upstream/Tests/Cloner/VarClonerTest.php", 26);
    let this = Fixture::object(&Arc::new(ClassInfo::new(TEST_CLASS)), &[]);

    let mut cloner = VarCloner::new(Some(vec![
        (
            "*".to_owned(),
            caster(|_, _, _, _, _| {
                let mut a = PhpArray::new();
                a.insert("foo", Value::Int(123));
                Ok(a)
            }),
        ),
        (
            TEST_CLASS.to_owned(),
            caster(|_, mut array, _, _, _| {
                let foo = match array.get(&Key::from("foo")) {
                    Some(Value::Int(i)) => *i,
                    _ => 0,
                };
                array.insert("foo", Value::Int(foo + 1));
                Ok(array)
            }),
        ),
    ]));
    let clone = cloner.clone_var_filtered(&this, 0);

    assert_string_matches_format(CASTER.as_bytes(), &print_r(&clone.to_value()));
}

const CASTER: &str = concat!(
    "Symfony\\Component\\VarDumper\\Cloner\\Data Object\n",
    "(\n",
    "    [data:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => Array\n",
    "        (\n",
    "            [0] => Array\n",
    "                (\n",
    "                    [0] => Symfony\\Component\\VarDumper\\Cloner\\Stub Object\n",
    "                        (\n",
    "                            [type] => 4\n",
    "                            [class] => %s\n",
    "                            [value] => \n",
    "                            [cut] => 0\n",
    "                            [handle] => %i\n",
    "                            [refCount] => 0\n",
    "                            [position] => 1\n",
    "                            [attr] => Array\n",
    "                                (\n",
    "                                    [file] => %a%eVarClonerTest.php\n",
    "                                    [line] => 26\n",
    "                                )\n",
    "\n",
    "                        )\n",
    "\n",
    "                )\n",
    "\n",
    "            [1] => Array\n",
    "                (\n",
    "                    [foo] => 124\n",
    "                )\n",
    "\n",
    "        )\n",
    "\n",
    "    [position:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 0\n",
    "    [key:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 0\n",
    "    [maxDepth:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 20\n",
    "    [maxItemsPerDepth:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => -1\n",
    "    [useRefHandles:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => -1\n",
    "    [context:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => Array\n",
    "        (\n",
    "        )\n",
    "\n",
    ")\n",
);

#[test]
fn testPhp81Enums() {
    let fixtures = "Symfony\\Component\\VarDumper\\Tests\\Fixtures\\";
    let class = format!("{fixtures}Php81Enums");
    let unit = format!("{fixtures}UnitEnumFixture");
    let backed = format!("{fixtures}BackedEnumFixture");
    for (name, file) in [
        (&class, "Php81Enums.php"),
        (&unit, "UnitEnumFixture.php"),
        (&backed, "BackedEnumFixture.php"),
    ] {
        reflection::register_class(
            name,
            format!("/upstream/Tests/Fixtures/{file}").as_bytes(),
            5,
        );
    }
    let info = Arc::new(
        ClassInfo::new(&class)
            .property(PropertyInfo::new("e1").typed(&unit))
            .property(PropertyInfo::new("e2").typed(&backed)),
    );
    let data = Fixture::object(
        &info,
        &[
            (
                "e1",
                Value::Object(EnumCase::new(&unit, "Hearts", None).object()),
            ),
            (
                "e2",
                Value::Object(EnumCase::new(&backed, "Diamonds", Some(s("D"))).object()),
            ),
        ],
    );

    let clone = VarCloner::default().clone_var_filtered(&data, 0);

    assert_string_matches_format(PHP81_ENUMS.as_bytes(), &print_r(&clone.to_value()));
}

const PHP81_ENUMS: &str = concat!(
    "Symfony\\Component\\VarDumper\\Cloner\\Data Object\n",
    "(\n",
    "    [data:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => Array\n",
    "        (\n",
    "            [0] => Array\n",
    "                (\n",
    "                    [0] => Symfony\\Component\\VarDumper\\Cloner\\Stub Object\n",
    "                        (\n",
    "                            [type] => 4\n",
    "                            [class] => Symfony\\Component\\VarDumper\\Tests\\Fixtures\\Php81Enums\n",
    "                            [value] => \n",
    "                            [cut] => 0\n",
    "                            [handle] => %i\n",
    "                            [refCount] => 0\n",
    "                            [position] => 1\n",
    "                            [attr] => Array\n",
    "                                (\n",
    "                                    [file] => %s\n",
    "                                    [line] => 5\n",
    "                                )\n",
    "\n",
    "                        )\n",
    "\n",
    "                )\n",
    "\n",
    "            [1] => Array\n",
    "                (\n",
    "                    [e1] => Symfony\\Component\\VarDumper\\Cloner\\Stub Object\n",
    "                        (\n",
    "                            [type] => 4\n",
    "                            [class] => Symfony\\Component\\VarDumper\\Tests\\Fixtures\\UnitEnumFixture\n",
    "                            [value] => \n",
    "                            [cut] => 0\n",
    "                            [handle] => %i\n",
    "                            [refCount] => 0\n",
    "                            [position] => 2\n",
    "                            [attr] => Array\n",
    "                                (\n",
    "                                    [file] => %s\n",
    "                                    [line] => 5\n",
    "                                )\n",
    "\n",
    "                        )\n",
    "\n",
    "                    [e2] => Symfony\\Component\\VarDumper\\Cloner\\Stub Object\n",
    "                        (\n",
    "                            [type] => 4\n",
    "                            [class] => Symfony\\Component\\VarDumper\\Tests\\Fixtures\\BackedEnumFixture\n",
    "                            [value] => \n",
    "                            [cut] => 0\n",
    "                            [handle] => %i\n",
    "                            [refCount] => 0\n",
    "                            [position] => 3\n",
    "                            [attr] => Array\n",
    "                                (\n",
    "                                    [file] => %s\n",
    "                                    [line] => 5\n",
    "                                )\n",
    "\n",
    "                        )\n",
    "\n",
    "                )\n",
    "\n",
    "            [2] => Array\n",
    "                (\n",
    "                    [name] => Hearts\n",
    "                )\n",
    "\n",
    "            [3] => Array\n",
    "                (\n",
    "                    [name] => Diamonds\n",
    "                    [value] => D\n",
    "                )\n",
    "\n",
    "        )\n",
    "\n",
    "    [position:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 0\n",
    "    [key:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 0\n",
    "    [maxDepth:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => 20\n",
    "    [maxItemsPerDepth:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => -1\n",
    "    [useRefHandles:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => -1\n",
    "    [context:Symfony\\Component\\VarDumper\\Cloner\\Data:private] => Array\n",
    "        (\n",
    "        )\n",
    "\n",
    ")\n",
);
