//! What the YAML and XML loader tests share: the mapping files and the
//! metadata `constraint-mapping.yml` and `constraint-mapping.xml` give
//! `Entity`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::all::All;
use php2rs_rustfony_validator::constraints::callback::{Callback, CallbackTarget};
use php2rs_rustfony_validator::constraints::choice::{Choice, ChoiceOptions};
use php2rs_rustfony_validator::constraints::collection::{Collection, CollectionOptions, Field};
use php2rs_rustfony_validator::constraints::composite::list;
use php2rs_rustfony_validator::constraints::email::{Email, EmailOptions};
use php2rs_rustfony_validator::constraints::existence::{Optional, Required};
use php2rs_rustfony_validator::constraints::group_sequence::GroupSequence;
use php2rs_rustfony_validator::constraints::is_true::IsTrue;
use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::range::{Range, RangeOptions};
use php2rs_rustfony_validator::constraints::sequentially::Sequentially;
use php2rs_rustfony_validator::constraints::type_constraint::Type;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::loader::LoaderInterface;

use crate::class_def::fixture;
use crate::common::shared;
use crate::fixtures::{ConstraintA, ConstraintB};

/// `__DIR__.'/'.$name` for the mapping files next to the tests.
pub fn mapping_file(name: &str) -> String {
    format!(
        "{}/tests/data/mapping/loader/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

pub fn entity() -> String {
    fixture("NestedAttribute\\Entity")
}

pub fn not_null() -> ConstraintRef {
    shared(NotNull::new(None, Common::default()))
}

pub fn range(options: RangeOptions) -> Result<ConstraintRef, Box<dyn std::error::Error>> {
    Ok(shared(Range::new(options)?))
}

pub fn range_min(min: i64) -> Result<ConstraintRef, Box<dyn std::error::Error>> {
    range(RangeOptions {
        min: Value::Int(min),
        ..RangeOptions::default()
    })
}

/// The expected metadata of `Entity` in `testLoadClassMetadata()`:
/// `between` are the class constraints after the callbacks, which the
/// two files list differently.
pub fn expected_entity(
    between: Vec<ConstraintRef>,
) -> Result<ClassMetadata, Box<dyn std::error::Error>> {
    let mut expected = ClassMetadata::new(&entity());
    expected.set_group_sequence(GroupSequence::new(["Foo", "Entity"]))?;
    expected.add_constraint(shared(ConstraintA::new(Value::Null, Value::Null, None)))?;
    expected.add_constraint(shared(ConstraintB::default()))?;
    expected.add_constraint(shared(Callback::new(
        CallbackTarget::Method("validateMe".to_owned()),
        Common::default(),
    )))?;
    expected.add_constraint(shared(Callback::new(
        CallbackTarget::Method("validateMeStatic".to_owned()),
        Common::default(),
    )))?;
    expected.add_constraint(shared(Callback::new(
        CallbackTarget::Array(
            Value::string(fixture("CallbackClass")),
            "callback".to_owned(),
        ),
        Common::default(),
    )))?;
    for constraint in between {
        expected.add_constraint(constraint)?;
    }
    expected.add_property_constraint("firstName", not_null())?;
    for _ in 0..2 {
        expected.add_property_constraint(
            "firstName",
            shared(All::new(
                list([not_null(), range_min(3)?]),
                Common::default(),
            )?),
        )?;
    }
    expected.add_property_constraint(
        "firstName",
        shared(Sequentially::new(
            list([
                shared(Type::new(Some("object".into()), None, Common::default())?),
                shared(Valid::default()),
            ]),
            Common::default(),
        )?),
    )?;
    expected.add_property_constraint(
        "firstName",
        shared(Collection::new(
            Some(vec![
                (
                    Key::from("foo"),
                    Field::from(vec![not_null(), range_min(3)?]),
                ),
                (Key::from("bar"), Field::from(vec![range_min(5)?])),
                (
                    Key::from("baz"),
                    Field::from(shared(Required::new(
                        list([shared(Email::new(EmailOptions::default())?)]),
                        Common::default(),
                    )?)),
                ),
                (
                    Key::from("qux"),
                    Field::from(shared(Optional::new(
                        list([shared(NotBlank::new(NotBlankOptions::default()))]),
                        Common::default(),
                    )?)),
                ),
            ]),
            CollectionOptions::default(),
        )?),
    )?;
    expected.add_property_constraint(
        "firstName",
        shared(Choice::new(ChoiceOptions {
            message: Some("Must be one of %choices%".to_owned()),
            choices: Some(PhpArray::list([Value::string("A"), Value::string("B")])),
            ..ChoiceOptions::default()
        })),
    )?;
    expected.add_getter_constraint("lastName", not_null())?;
    expected.add_getter_constraint("valid", shared(IsTrue::new(None, Common::default())))?;
    expected.add_getter_constraint("permissions", shared(IsTrue::new(None, Common::default())))?;
    Ok(expected)
}

/// `testLoadGroupSequenceCascadingTheCurrentGroup()` of the two loaders.
pub fn load_group_sequence_cascading_the_current_group(
    loader: &dyn LoaderInterface,
    class: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut metadata = ClassMetadata::new(class);

    loader.load_class_metadata(&mut metadata)?;

    let group_sequence = metadata.get_group_sequence().ok_or("a group sequence")?;
    assert_eq!(
        group_sequence.groups,
        GroupSequence::new(["Foo", "GroupSequenceCascadeEntity"]).groups
    );
    assert!(group_sequence.cascade_current_group);
    Ok(())
}
