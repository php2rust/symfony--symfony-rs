//! Port of Symfony\Component\VarDumper\Tests\Caster\SplCasterTest.php.
//!
//! `__FILE__` is the upstream test file (`upstream/`; the file tests skip
//! when it is not fetched). The PHP subclasses of the test file
//! (`ArrayObject@anonymous` with a dynamic property, `MyArrayIterator`
//! with a private property, `BadSplFileInfo` whose constructor does not
//! call the parent's) are objects that hold the SPL object they extend as
//! [`PhpObject::internal_parent`].
//!
//! Upstream: symfony/var-dumper Tests/Caster/SplCasterTest.php

use std::path::PathBuf;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::object::{ArrayIterator, ArrayObject, StdClass};
use php2rs_compatibility_tools::value::spl::{SplDoublyLinkedList, SplObjectStorage, WeakMap};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;
use rstest::rstest;
use symfony_finder::spl_file::{FileInfoObject, FileObject};

fn assert_dump_equals(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_equals(&Value::from(expected), data, 0, "");
}

fn assert_dump_matches_format(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_matches_format(&Value::from(expected), data, 0, "");
}

/// `__FILE__`: the upstream SplCasterTest.php, when `upstream/` is
/// fetched.
fn this_file() -> Option<String> {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/var-dumper/Tests/Caster/SplCasterTest.php");
    let Some(file) = php2rs_compatibility_tools::value::path::realpath(
        &php2rs_compatibility_tools::value::path::from_path(&file),
    ) else {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        return None;
    };
    String::from_utf8(file).ok()
}

const FILE_INFO_DUMP: &str = r#"SplFileInfo {
%Apath: "%sCaster"
  filename: "SplCasterTest.php"
  basename: "SplCasterTest.php"
  pathname: "%sSplCasterTest.php"
  extension: "php"
  realPath: "%sSplCasterTest.php"
  aTime: %s-%s-%d %d:%d:%d
  mTime: %s-%s-%d %d:%d:%d
  cTime: %s-%s-%d %d:%d:%d
  inode: %i
  size: %d
  perms: 0%d
  owner: %d
  group: %d
  type: "file"
  writable: true
  readable: true
  executable: false
  file: true
  dir: false
  link: false
%A}"#;

const URL_INFO_DUMP: &str = r#"SplFileInfo {
%Apath: "http://example.com"
  filename: "about"
  basename: "about"
  pathname: "http://example.com/about"
  extension: ""
  realPath: false
%A}"#;

#[rstest]
#[case::this_file(None, FILE_INFO_DUMP)]
#[case::url(Some("http://example.com/about"), URL_INFO_DUMP)]
fn testCastFileInfo(#[case] file: Option<&str>, #[case] dump: &str) {
    let file = match file {
        Some(url) => url.to_owned(),
        None => match this_file() {
            Some(file) => file,
            None => return,
        },
    };
    assert_dump_matches_format(dump, &Value::new_object(FileInfoObject::new(file)));
}

#[test]
fn testCastFileObject() {
    let Some(file) = this_file() else {
        return;
    };
    let var = FileObject::new(file.as_bytes()).unwrap();
    // DROP_NEW_LINE | SKIP_EMPTY
    var.set_flags(1 | 4);
    let dump = r#"SplFileObject {
%Apath: "%sCaster"
  filename: "SplCasterTest.php"
  basename: "SplCasterTest.php"
  pathname: "%sSplCasterTest.php"
  extension: "php"
  realPath: "%sSplCasterTest.php"
  aTime: %s-%s-%d %d:%d:%d
  mTime: %s-%s-%d %d:%d:%d
  cTime: %s-%s-%d %d:%d:%d
  inode: %i
  size: %d
  perms: 0%d
  owner: %d
  group: %d
  type: "file"
  writable: true
  readable: true
  executable: false
  file: true
  dir: false
  link: false
%AcsvControl: array:%d [
    0 => ","
    1 => """
%A]
  flags: DROP_NEW_LINE|SKIP_EMPTY
  maxLineLen: 0
  fstat: array:26 [
    "dev" => %i
    "ino" => %i
    "nlink" => %d
    "rdev" => 0
    "blksize" => %i
    "blocks" => %i
     …20
  ]
  eof: false
  key: 0
}"#;
    assert_dump_matches_format(dump, &Value::new_object(var));
}

#[rstest]
#[case::fifo(SplDoublyLinkedList::IT_MODE_FIFO, "IT_MODE_FIFO | IT_MODE_KEEP")]
#[case::lifo(SplDoublyLinkedList::IT_MODE_LIFO, "IT_MODE_LIFO | IT_MODE_KEEP")]
#[case::fifo_delete(
    SplDoublyLinkedList::IT_MODE_FIFO | SplDoublyLinkedList::IT_MODE_DELETE,
    "IT_MODE_FIFO | IT_MODE_DELETE"
)]
#[case::lifo_delete(
    SplDoublyLinkedList::IT_MODE_LIFO | SplDoublyLinkedList::IT_MODE_DELETE,
    "IT_MODE_LIFO | IT_MODE_DELETE"
)]
fn testCastSplDoublyLinkedList(#[case] mode_value: i64, #[case] mode_dump: &str) {
    let var = SplDoublyLinkedList::new();
    var.set_iterator_mode(mode_value);
    let dump = format!("SplDoublyLinkedList {{\n%Amode: {mode_dump}\n  dllist: []\n}}");
    assert_dump_matches_format(&dump, &Value::new_object(var));
}

fn std_class() -> Object {
    php2rs_compatibility_tools::value::value::new_object(StdClass::default())
}

#[test]
fn testCastObjectStorageIsntModified() {
    let var = Value::new_object(SplObjectStorage::new());
    let Value::Object(storage) = &var else {
        unreachable!("an object");
    };
    storage
        .offset_set(Some(&Value::Object(std_class())), Value::Null)
        .unwrap()
        .unwrap();
    storage.call_method("rewind", &[]).unwrap().unwrap();
    let Value::Object(current) = storage.call_method("current", &[]).unwrap().unwrap() else {
        panic!("an object");
    };

    assert_dump_matches_format("%A", &var);
    let Value::Object(after) = storage.call_method("current", &[]).unwrap().unwrap() else {
        panic!("an object");
    };
    assert!(php2rs_compatibility_tools::value::value::same_object(
        &current, &after
    ));
}

#[test]
fn testCastObjectStorageDumpsInfo() {
    let var = SplObjectStorage::new();
    let now = DateTimeImmutable::new("now", Some(&DateTimeZone::utc())).unwrap();
    var.attach(std_class(), Value::new_object(now));

    assert_dump_matches_format("%ADateTimeImmutable%A", &Value::new_object(var));
}

/// `new #[\AllowDynamicProperties] class([123]) extends \ArrayObject {}`
/// with `$var->foo = 234`.
#[derive(Debug)]
struct AnonymousArrayObject {
    parent: ArrayObject,
    foo: Value,
}

impl PhpObject for AnonymousArrayObject {
    fn class(&self) -> &'static str {
        "ArrayObject@anonymous\0/upstream/Tests/Caster/SplCasterTest.php:153$0"
    }

    /// The storage, or with `STD_PROP_LIST` the dynamic property.
    fn properties(&self) -> PhpArray {
        if self.parent.flags() & ArrayObject::STD_PROP_LIST == 0 {
            self.parent.properties()
        } else {
            let mut properties = PhpArray::new();
            properties.insert("foo", self.foo.clone());
            properties
        }
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\') == ArrayObject::CLASS || self.parent.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        self.parent.methods()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.parent.call_method(name, arguments)
    }

    fn internal_parent(&self) -> Option<&dyn PhpObject> {
        Some(&self.parent)
    }
}

#[test]
fn testCastArrayObject() {
    let var = AnonymousArrayObject {
        parent: ArrayObject::new(PhpArray::list([Value::Int(123)])),
        foo: Value::Int(234),
    };

    let expected = r#"ArrayObject@anonymous {
  +"foo": 234
  storage: array:1 [
    0 => 123
  ]
  flag::STD_PROP_LIST: false
  flag::ARRAY_AS_PROPS: false
  iteratorClass: "ArrayIterator"
}"#;
    assert_dump_equals(expected, &Value::new_object(var));
}

const MY_ARRAY_ITERATOR: &str = "Symfony\\Component\\VarDumper\\Tests\\Caster\\MyArrayIterator";

/// `class MyArrayIterator extends \ArrayIterator { private $foo = 123; }`.
#[derive(Debug)]
struct MyArrayIterator {
    parent: ArrayIterator,
}

impl MyArrayIterator {
    fn members() -> PhpArray {
        let mut members = PhpArray::new();
        members.insert(
            Key::from(format!("\0{MY_ARRAY_ITERATOR}\0foo").as_str()),
            Value::Int(123),
        );
        members
    }
}

impl PhpObject for MyArrayIterator {
    fn class(&self) -> &str {
        MY_ARRAY_ITERATOR
    }

    fn properties(&self) -> PhpArray {
        self.parent.properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\') == ArrayIterator::CLASS || self.parent.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        self.parent.methods()
    }

    /// `__serialize()` gives the private property as a member.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("__serialize") {
            return Some(Ok(Value::Array(PhpArray::list([
                Value::Int(self.parent.flags()),
                Value::Array(self.parent.storage()),
                Value::Array(Self::members()),
                Value::Null,
            ]))));
        }
        self.parent.call_method(name, arguments)
    }

    fn internal_parent(&self) -> Option<&dyn PhpObject> {
        Some(&self.parent)
    }
}

#[test]
fn testArrayIterator() {
    let var = MyArrayIterator {
        parent: ArrayIterator::new(PhpArray::list([Value::Int(234)])),
    };

    let expected = r"Symfony\Component\VarDumper\Tests\Caster\MyArrayIterator {
  -foo: 123
  storage: array:1 [
    0 => 234
  ]
  flag::STD_PROP_LIST: false
  flag::ARRAY_AS_PROPS: false
}";
    assert_dump_equals(expected, &Value::new_object(var));
}

/// `class BadSplFileInfo extends \SplFileInfo { public function
/// __construct() {} }`: every method is PHP's "Object not initialized"
/// `Error`.
#[derive(Debug)]
struct BadSplFileInfo;

impl PhpObject for BadSplFileInfo {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\VarDumper\\Tests\\Caster\\BadSplFileInfo"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(class.trim_start_matches('\\'), "SplFileInfo" | "Stringable")
    }

    fn call_method(&self, _name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Err(Thrown::new("Error", "Object not initialized", 0)))
    }
}

#[test]
fn testBadSplFileInfo() {
    let expected = r#"Symfony\Component\VarDumper\Tests\Caster\BadSplFileInfo {
  ⚠: "The parent constructor was not called: the object is in an invalid state"
}"#;
    assert_dump_equals(expected, &Value::new_object(BadSplFileInfo));
}

#[test]
fn testWeakMap() {
    let var = WeakMap::new();
    let obj = std_class();
    var.set(&obj, Value::Int(123));

    let expected = "WeakMap {
  map: array:1 [
    0 => {
      object: {}
      data: 123
    }
  ]
}";
    assert_dump_equals(expected, &Value::new_object(var));
    drop(obj);
}
