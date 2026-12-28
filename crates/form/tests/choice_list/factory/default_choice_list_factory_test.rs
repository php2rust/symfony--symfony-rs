//! Port of DefaultChoiceListFactoryTest.php. The test's methods used as
//! callables (`$this->getValue(...)`) are the functions below; the
//! `*AsCallable` and `*AsClosure` tests pass the same function.
//!
//! Upstream: symfony/form Tests/ChoiceList/Factory/DefaultChoiceListFactoryTest.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{ArrayIterator, StringableObject};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use php2rs_rustfony_form::Callable;
use php2rs_rustfony_form::choice_list::factory::{
    ChoiceListFactoryInterface, DefaultChoiceListFactory, ViewOptions,
};
use php2rs_rustfony_form::choice_list::loader::FilterChoiceLoaderDecorator;
use php2rs_rustfony_form::choice_list::view::{
    ChoiceGroupView, ChoiceListView, ChoiceListViewRef, ChoiceView,
};
use php2rs_rustfony_form::choice_list::{
    ArrayChoiceList, ChoiceListInterface, ChoiceListRef, LazyChoiceList,
};
use php2rs_rustfony_form::exception::Error;
use symfony_translation::translatable_message::TranslatableMessage;

use crate::choice_list::assertion::assert_equals_lazy_choice_list;
use crate::common::{assert_equals, assert_same, object, property};
use crate::fixtures::array_choice_loader::array_choice_loader;

/// The state `setUp()` builds.
struct Test {
    obj1: Value,
    obj2: Value,
    obj3: Value,
    obj4: Value,
    list: ChoiceListRef,
    factory: DefaultChoiceListFactory,
}

/// `setUp()`.
fn set_up() -> Result<Test, Error> {
    let obj1 = object(arr![
        "label" => "A", "index" => "w", "value" => "a", "preferred" => false,
        "group" => "Group 1", "attr" => arr![], "labelTranslationParameters" => arr![],
    ]);
    let obj2 = object(arr![
        "label" => "B", "index" => "x", "value" => "b", "preferred" => true,
        "group" => "Group 1", "attr" => arr!["attr1" => "value1"],
        "labelTranslationParameters" => arr![],
    ]);
    let obj3 = object(arr![
        "label" => "C", "index" => "y", "value" => 1, "preferred" => true,
        "group" => "Group 2", "attr" => arr!["attr2" => "value2"],
        "labelTranslationParameters" => arr![],
    ]);
    let obj4 = object(arr![
        "label" => "D", "index" => "z", "value" => 2, "preferred" => false,
        "group" => "Group 2", "attr" => arr![],
        "labelTranslationParameters" => arr!["%placeholder1%" => "value1"],
    ]);
    let list = ArrayChoiceList::new(
        &arr!["A" => obj1.clone(), "B" => obj2.clone(), "C" => obj3.clone(), "D" => obj4.clone()],
        None,
    )?;
    Ok(Test {
        obj1,
        obj2,
        obj3,
        obj4,
        list: Arc::new(list),
        factory: DefaultChoiceListFactory::new(),
    })
}

/// The `$i`th argument of a call.
fn arg(arguments: &[Value], i: usize) -> Value {
    arguments.get(i).cloned().unwrap_or(Value::Null)
}

/// `$object->$name` of the first argument, as a callable.
fn property_of(name: &'static str) -> Callable {
    Callable::new(move |arguments| Ok(property(&arg(arguments, 0), name)))
}

/// `getValue()`.
fn get_value() -> Callable {
    property_of("value")
}

/// A callable that returns what `f` gives for its arguments.
fn callable(f: impl Fn(&[Value]) -> Value + Send + Sync + 'static) -> Callable {
    Callable::new(move |arguments| Ok(f(arguments)))
}

/// `$a === $b` on strings.
fn is(value: &Value, string: &str) -> bool {
    value.identical(&Value::from(string))
}

/// `switch ($x) { case 'k': return 'v'; ... }`.
fn switch(x: &Value, cases: &[(&str, &str)]) -> Value {
    cases
        .iter()
        .find(|(case, _)| {
            php2rs_compatibility_tools::value::compare::loose_equals(x, &Value::from(*case))
        })
        .map_or(Value::Null, |(_, result)| Value::from(*result))
}

impl Test {
    fn choices(&self) -> Value {
        Value::from(arr![
            "A" => self.obj1.clone(), "B" => self.obj2.clone(),
            "C" => self.obj3.clone(), "D" => self.obj4.clone(),
        ])
    }

    fn grouped(&self) -> PhpArray {
        arr![
            "Group 1" => arr!["A" => self.obj1.clone(), "B" => self.obj2.clone()],
            "Group 2" => arr!["C" => self.obj3.clone(), "D" => self.obj4.clone()],
        ]
    }

    /// `isPreferred()`.
    fn is_preferred(&self) -> Callable {
        let (obj2, obj3) = (self.obj2.clone(), self.obj3.clone());
        callable(move |a| {
            let object = arg(a, 0);
            Value::Bool(obj2.identical(&object) || obj3.identical(&object))
        })
    }

    /// `getGroup()`.
    fn get_group(&self) -> Callable {
        let (obj1, obj2) = (self.obj1.clone(), self.obj2.clone());
        callable(move |a| {
            let object = arg(a, 0);
            Value::from(if obj1.identical(&object) || obj2.identical(&object) {
                "Group 1"
            } else {
                "Group 2"
            })
        })
    }

    /// `getGroupArray()`.
    fn get_group_array(&self) -> Callable {
        let (obj1, obj2) = (self.obj1.clone(), self.obj2.clone());
        callable(move |a| {
            let object = arg(a, 0);
            Value::from(if obj1.identical(&object) || obj2.identical(&object) {
                list!["Group 1", "Group 2"]
            } else {
                list!["Group 3"]
            })
        })
    }

    /// `getGroupAsObject()`: a `DefaultChoiceListFactoryTest_Castable`.
    fn get_group_as_object(&self) -> Callable {
        let (obj1, obj2) = (self.obj1.clone(), self.obj2.clone());
        callable(move |a| {
            let object = arg(a, 0);
            let group = if obj1.identical(&object) || obj2.identical(&object) {
                "Group 1"
            } else {
                "Group 2"
            };
            Value::new_object(StringableObject::new(
                "Symfony\\Component\\Form\\Tests\\ChoiceList\\Factory\\DefaultChoiceListFactoryTest_Castable",
                group,
            ))
        })
    }

    /// `getGroupAsTranslatableMessage()`.
    fn get_group_as_translatable_message(&self) -> Callable {
        let (obj1, obj2) = (self.obj1.clone(), self.obj2.clone());
        callable(move |a| {
            let object = arg(a, 0);
            let group = if obj1.identical(&object) || obj2.identical(&object) {
                "group.1"
            } else {
                "group.2"
            };
            TranslatableMessage::new(group, arr!["%param%" => "value"], None).value()
        })
    }

    /// `[$this->obj2, $this->obj3]`.
    fn preferred(&self) -> Value {
        Value::from(list![self.obj2.clone(), self.obj3.clone()])
    }

    fn create_view(&self, options: &ViewOptions) -> Result<ChoiceListViewRef, Error> {
        self.factory.create_view(&self.list, options)
    }

    /// `createView($this->list, [$this->obj2, $this->obj3], ...)`.
    fn create_preferred_view(&self, options: ViewOptions) -> Result<ChoiceListViewRef, Error> {
        self.create_view(&ViewOptions {
            preferred_choices: self.preferred(),
            ..options
        })
    }

    /// `assertObjectListWithGeneratedValues()`.
    fn assert_object_list_with_generated_values(
        &self,
        list: &dyn ChoiceListInterface,
    ) -> Result<(), Error> {
        assert_same(&list!["0", "1", "2", "3"], &list.get_values()?);
        assert_same(
            &arr![0 => self.obj1.clone(), 1 => self.obj2.clone(), 2 => self.obj3.clone(), 3 => self.obj4.clone()],
            &list.get_choices()?,
        );
        assert_same(
            &arr![0 => "A", 1 => "B", 2 => "C", 3 => "D"],
            &list.get_original_keys()?,
        );
        Ok(())
    }

    /// `assertObjectListWithCustomValues()`.
    fn assert_object_list_with_custom_values(
        &self,
        list: &dyn ChoiceListInterface,
    ) -> Result<(), Error> {
        assert_same(&list!["a", "b", "1", "2"], &list.get_values()?);
        assert_same(
            &arr!["a" => self.obj1.clone(), "b" => self.obj2.clone(), 1 => self.obj3.clone(), 2 => self.obj4.clone()],
            &list.get_choices()?,
        );
        assert_same(
            &arr!["a" => "A", "b" => "B", 1 => "C", 2 => "D"],
            &list.get_original_keys()?,
        );
        Ok(())
    }

    /// The four views without attributes, by the given indices.
    fn flat(&self, indices: [&str; 4]) -> PhpArray {
        let [w, x, y, z] = indices;
        arr![
            w => choice_view(&self.obj1, "0", "A"),
            x => choice_view(&self.obj2, "1", "B"),
            y => choice_view(&self.obj3, "2", "C"),
            z => choice_view(&self.obj4, "3", "D"),
        ]
    }

    /// `assertFlatView()`.
    fn assert_flat_view(&self, view: ChoiceListViewRef) {
        assert_list_view(
            ChoiceListView::new(
                self.flat(["0", "1", "2", "3"]),
                arr![1 => choice_view(&self.obj2, "1", "B"), 2 => choice_view(&self.obj3, "2", "C")],
            ),
            view,
        );
    }

    /// `assertFlatViewWithCustomIndices()`.
    fn assert_flat_view_with_custom_indices(&self, view: ChoiceListViewRef) {
        assert_list_view(
            ChoiceListView::new(
                self.flat(["w", "x", "y", "z"]),
                arr!["x" => choice_view(&self.obj2, "1", "B"), "y" => choice_view(&self.obj3, "2", "C")],
            ),
            view,
        );
    }

    /// `assertFlatViewWithAttr()`.
    fn assert_flat_view_with_attr(&self, view: ChoiceListViewRef) {
        let b = || {
            ChoiceView::new(
                self.obj2.clone(),
                "1",
                "B".into(),
                arr!["attr1" => "value1"],
                arr![],
            )
            .object()
        };
        let c = || {
            ChoiceView::new(
                self.obj3.clone(),
                "2",
                "C".into(),
                arr!["attr2" => "value2"],
                arr![],
            )
            .object()
        };
        assert_list_view(
            ChoiceListView::new(
                arr![
                    0 => choice_view(&self.obj1, "0", "A"),
                    1 => b(),
                    2 => c(),
                    3 => choice_view(&self.obj4, "3", "D"),
                ],
                arr![1 => b(), 2 => c()],
            ),
            view,
        );
    }

    /// `assertFlatViewWithlabelTranslationParameters()`.
    fn assert_flat_view_with_label_translation_parameters(&self, view: ChoiceListViewRef) {
        assert_list_view(
            ChoiceListView::new(
                arr![
                    0 => choice_view(&self.obj1, "0", "A"),
                    1 => choice_view(&self.obj2, "1", "B"),
                    2 => choice_view(&self.obj3, "2", "C"),
                    3 => ChoiceView::new(
                        self.obj4.clone(), "3", "D".into(), arr![],
                        arr!["%placeholder1%" => "value1"],
                    ).object(),
                ],
                arr![1 => choice_view(&self.obj2, "1", "B"), 2 => choice_view(&self.obj3, "2", "C")],
            ),
            view,
        );
    }

    /// `assertGroupedView()`.
    fn assert_grouped_view(&self, view: ChoiceListViewRef) {
        assert_list_view(
            ChoiceListView::new(
                arr![
                    "Group 1" => group("Group 1", arr![
                        0 => choice_view(&self.obj1, "0", "A"),
                        1 => choice_view(&self.obj2, "1", "B"),
                    ]),
                    "Group 2" => group("Group 2", arr![
                        2 => choice_view(&self.obj3, "2", "C"),
                        3 => choice_view(&self.obj4, "3", "D"),
                    ]),
                ],
                arr![
                    "Group 1" => group("Group 1", arr![1 => choice_view(&self.obj2, "1", "B")]),
                    "Group 2" => group("Group 2", arr![2 => choice_view(&self.obj3, "2", "C")]),
                ],
            ),
            view,
        );
    }

    /// `assertGroupedViewWithChoiceDuplication()`.
    fn assert_grouped_view_with_choice_duplication(&self, view: ChoiceListViewRef) {
        assert_list_view(
            ChoiceListView::new(
                arr![
                    "Group 1" => group("Group 1", arr![
                        0 => choice_view(&self.obj1, "0", "A"),
                        2 => choice_view(&self.obj2, "1", "B"),
                    ]),
                    "Group 2" => group("Group 2", arr![
                        1 => choice_view(&self.obj1, "0", "A"),
                        3 => choice_view(&self.obj2, "1", "B"),
                    ]),
                    "Group 3" => group("Group 3", arr![
                        4 => choice_view(&self.obj3, "2", "C"),
                        5 => choice_view(&self.obj4, "3", "D"),
                    ]),
                ],
                arr![],
            ),
            view,
        );
    }
}

/// `new ChoiceView($obj, $value, $label)`.
fn choice_view(obj: &Value, value: &str, label: &str) -> Value {
    ChoiceView::new(obj.clone(), value, Value::from(label), arr![], arr![]).object()
}

/// `new ChoiceGroupView($label, $choices)`.
fn group(label: &str, choices: PhpArray) -> Value {
    ChoiceGroupView::new(label, choices).object()
}

/// `assertEquals()` on choice list views.
#[track_caller]
fn assert_list_view(expected: ChoiceListView, actual: ChoiceListViewRef) {
    assert_equals(
        &Value::new_object(expected),
        &Value::new_object(std::sync::Arc::unwrap_or_clone(actual)),
    );
}

#[test]
fn testCreateFromChoicesEmpty() -> Result<(), Error> {
    let t = set_up()?;
    let list =
        t.factory
            .create_list_from_choices(&Value::from(arr![]), &Value::Null, &Value::Null)?;

    assert_same(&arr![], &list.get_choices()?);
    assert_same(&arr![], &list.get_values()?);
    Ok(())
}

#[test]
fn testCreateFromChoicesFlat() -> Result<(), Error> {
    let t = set_up()?;
    let list = t
        .factory
        .create_list_from_choices(&t.choices(), &Value::Null, &Value::Null)?;
    t.assert_object_list_with_generated_values(list.as_ref())
}

/// `new \ArrayIterator($array)`.
fn array_iterator(array: Value) -> Value {
    let Value::Array(array) = array else {
        return array;
    };
    Value::new_object(ArrayIterator::new(array))
}

#[test]
fn testCreateFromChoicesFlatTraversable() -> Result<(), Error> {
    let t = set_up()?;
    let list = t.factory.create_list_from_choices(
        &array_iterator(t.choices()),
        &Value::Null,
        &Value::Null,
    )?;
    t.assert_object_list_with_generated_values(list.as_ref())
}

#[test]
fn testCreateFromChoicesFlatValuesAsCallable() -> Result<(), Error> {
    let t = set_up()?;
    let list =
        t.factory
            .create_list_from_choices(&t.choices(), &get_value().to_value(), &Value::Null)?;
    t.assert_object_list_with_custom_values(list.as_ref())
}

#[test]
fn testCreateFromChoicesFlatValuesAsClosure() -> Result<(), Error> {
    let t = set_up()?;
    let list = t.factory.create_list_from_choices(
        &t.choices(),
        &property_of("value").to_value(),
        &Value::Null,
    )?;
    t.assert_object_list_with_custom_values(list.as_ref())
}

#[test]
fn testCreateFromChoicesGrouped() -> Result<(), Error> {
    let t = set_up()?;
    let list = t.factory.create_list_from_choices(
        &Value::from(t.grouped()),
        &Value::Null,
        &Value::Null,
    )?;
    t.assert_object_list_with_generated_values(list.as_ref())
}

#[test]
fn testCreateFromChoicesGroupedTraversable() -> Result<(), Error> {
    let t = set_up()?;
    let list = t.factory.create_list_from_choices(
        &array_iterator(Value::from(t.grouped())),
        &Value::Null,
        &Value::Null,
    )?;
    t.assert_object_list_with_generated_values(list.as_ref())
}

#[test]
fn testCreateFromChoicesGroupedValuesAsCallable() -> Result<(), Error> {
    let t = set_up()?;
    let list = t.factory.create_list_from_choices(
        &Value::from(t.grouped()),
        &get_value().to_value(),
        &Value::Null,
    )?;
    t.assert_object_list_with_custom_values(list.as_ref())
}

#[test]
fn testCreateFromChoicesGroupedValuesAsClosure() -> Result<(), Error> {
    let t = set_up()?;
    let list = t.factory.create_list_from_choices(
        &Value::from(t.grouped()),
        &property_of("value").to_value(),
        &Value::Null,
    )?;
    t.assert_object_list_with_custom_values(list.as_ref())
}

/// `static fn ($choice) => null !== $choice`.
fn not_null() -> Callable {
    callable(|a| Value::Bool(!matches!(arg(a, 0), Value::Null)))
}

#[test]
fn testCreateFromFilteredChoices() -> Result<(), Error> {
    let t = set_up()?;
    let list = t.factory.create_list_from_choices(
        &Value::from(arr![
            "A" => t.obj1.clone(), "B" => t.obj2.clone(), "C" => t.obj3.clone(),
            "D" => t.obj4.clone(), "E" => Value::Null, "F" => Value::Null,
        ]),
        &Value::Null,
        &not_null().to_value(),
    )?;
    t.assert_object_list_with_generated_values(list.as_ref())
}

impl Test {
    /// The grouped choices with a group of nulls and an empty group.
    fn grouped_with_empty(&self) -> Value {
        let mut choices = self.grouped();
        choices.insert(
            "Group 3",
            Value::from(arr!["E" => Value::Null, "F" => Value::Null]),
        );
        // empty group should be filtered
        choices.insert("Group 4", Value::from(arr![]));
        Value::from(choices)
    }
}

#[test]
fn testCreateFromChoicesGroupedAndFiltered() -> Result<(), Error> {
    let t = set_up()?;
    let list = t.factory.create_list_from_choices(
        &t.grouped_with_empty(),
        &Value::Null,
        &not_null().to_value(),
    )?;
    t.assert_object_list_with_generated_values(list.as_ref())
}

#[test]
fn testCreateFromChoicesGroupedAndFilteredTraversable() -> Result<(), Error> {
    let t = set_up()?;
    let list = t.factory.create_list_from_choices(
        &array_iterator(t.grouped_with_empty()),
        &Value::Null,
        &not_null().to_value(),
    )?;
    t.assert_object_list_with_generated_values(list.as_ref())
}

#[test]
fn testCreateFromLoader() -> Result<(), Error> {
    let t = set_up()?;
    let loader = array_choice_loader(arr![]);
    let list = t
        .factory
        .create_list_from_loader(loader.clone(), &Value::Null, &Value::Null)?;

    // assertEquals(new LazyChoiceList($loader), $list)
    let lazy = list.as_any().downcast_ref::<LazyChoiceList>();
    assert!(lazy.is_some_and(|lazy| {
        std::ptr::addr_eq(Arc::as_ptr(lazy.loader()), Arc::as_ptr(&loader))
            && lazy.value().is_none()
    }));
    Ok(())
}

#[test]
fn testCreateFromLoaderWithValues() -> Result<(), Error> {
    let t = set_up()?;
    let loader = array_choice_loader(arr![]);
    let value = callable(|_| Value::Null);
    let list =
        t.factory
            .create_list_from_loader(loader.clone(), &value.to_value(), &Value::Null)?;

    assert_equals_lazy_choice_list(&LazyChoiceList::new(loader, Some(value)), list.as_ref())
}

#[test]
fn testCreateFromLoaderWithFilter() -> Result<(), Error> {
    let t = set_up()?;
    let filter = callable(|_| Value::Null);
    let list = t.factory.create_list_from_loader(
        array_choice_loader(arr![]),
        &Value::Null,
        &filter.to_value(),
    )?;

    assert_equals_lazy_choice_list(
        &LazyChoiceList::new(
            Arc::new(FilterChoiceLoaderDecorator::new(
                array_choice_loader(arr![]),
                filter,
            )),
            None,
        ),
        list.as_ref(),
    )
}

#[test]
fn testCreateViewFlat() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_view(&ViewOptions::default())?;

    assert_list_view(
        ChoiceListView::new(t.flat(["0", "1", "2", "3"]), arr![]),
        view,
    );
    Ok(())
}

#[test]
fn testCreateViewFlatPreferredChoices() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions::default())?;
    t.assert_flat_view(view);
    Ok(())
}

/// The labels of views, by their keys.
fn labels(views: &PhpArray) -> PhpArray {
    let mut labels = PhpArray::new();
    for (key, view) in views.iter() {
        let label = view
            .as_object()
            .and_then(|o| o.downcast_ref::<ChoiceView>())
            .map_or(Value::Null, |view| view.label.clone());
        labels.insert(key.clone(), label);
    }
    labels
}

#[test]
fn testCreateViewFlatPreferredChoicesSameOrder() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_view(&ViewOptions {
        preferred_choices: Value::from(list![
            t.obj2.clone(),
            t.obj1.clone(),
            t.obj4.clone(),
            t.obj3.clone(),
        ]),
        ..ViewOptions::default()
    })?;

    assert_same(
        &arr![1 => "B", 0 => "A", 3 => "D", 2 => "C"],
        &labels(&view.preferred_choices),
    );
    Ok(())
}

#[test]
fn testCreateViewFlatPreferredChoiceGroupsSameOrder() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_view(&ViewOptions {
        preferred_choices: Value::from(list![
            t.obj4.clone(),
            t.obj2.clone(),
            t.obj1.clone(),
            t.obj3.clone(),
        ]),
        group_by: t.get_group().to_value(),
        ..ViewOptions::default()
    })?;

    let mut preferred_labels = PhpArray::new();
    for (key, group) in view.preferred_choices.iter() {
        let choices = group
            .as_object()
            .and_then(|o| o.downcast_ref::<ChoiceGroupView>())
            .map_or_default(|group| labels(&group.choices));
        preferred_labels.insert(key.clone(), Value::from(choices));
    }
    assert_equals(
        &Value::from(arr![
            "Group 2" => arr![2 => "C", 3 => "D"],
            "Group 1" => arr![0 => "A", 1 => "B"],
        ]),
        &Value::from(preferred_labels),
    );
    Ok(())
}

#[test]
fn testCreateViewFlatPreferredChoicesEmptyArray() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_view(&ViewOptions {
        preferred_choices: Value::from(arr![]),
        ..ViewOptions::default()
    })?;

    assert_list_view(
        ChoiceListView::new(t.flat(["0", "1", "2", "3"]), arr![]),
        view,
    );
    Ok(())
}

#[test]
fn testCreateViewFlatPreferredChoicesAsCallable() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_view(&ViewOptions {
        preferred_choices: t.is_preferred().to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatPreferredChoicesAsClosure() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_view(&ViewOptions {
        preferred_choices: t.is_preferred().to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatPreferredChoicesClosureReceivesKey() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_view(&ViewOptions {
        preferred_choices: callable(|a| {
            let key = arg(a, 1);
            Value::Bool(is(&key, "B") || is(&key, "C"))
        })
        .to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatPreferredChoicesClosureReceivesValue() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_view(&ViewOptions {
        preferred_choices: callable(|a| {
            let value = arg(a, 2);
            Value::Bool(is(&value, "1") || is(&value, "2"))
        })
        .to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatLabelAsCallable() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        label: property_of("label").to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatLabelAsClosure() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        label: property_of("label").to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatLabelClosureReceivesKey() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        label: callable(|a| arg(a, 1)).to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatLabelClosureReceivesValue() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        label: callable(|a| {
            switch(
                &arg(a, 2),
                &[("0", "A"), ("1", "B"), ("2", "C"), ("3", "D")],
            )
        })
        .to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatIndexAsCallable() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        index: property_of("index").to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_custom_indices(view);
    Ok(())
}

#[test]
fn testCreateViewFlatIndexAsClosure() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        index: property_of("index").to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_custom_indices(view);
    Ok(())
}

#[test]
fn testCreateViewFlatIndexClosureReceivesKey() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        index: callable(|a| {
            switch(
                &arg(a, 1),
                &[("A", "w"), ("B", "x"), ("C", "y"), ("D", "z")],
            )
        })
        .to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_custom_indices(view);
    Ok(())
}

#[test]
fn testCreateViewFlatIndexClosureReceivesValue() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        index: callable(|a| {
            switch(
                &arg(a, 2),
                &[("0", "w"), ("1", "x"), ("2", "y"), ("3", "z")],
            )
        })
        .to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_custom_indices(view);
    Ok(())
}

#[test]
fn testCreateViewFlatGroupByOriginalStructure() -> Result<(), Error> {
    let t = set_up()?;
    let mut choices = t.grouped();
    choices.insert("Group empty", Value::from(arr![]));
    let list: ChoiceListRef = Arc::new(ArrayChoiceList::new(&choices, None)?);

    let view = t.factory.create_view(
        &list,
        &ViewOptions {
            preferred_choices: t.preferred(),
            ..ViewOptions::default()
        },
    )?;
    t.assert_grouped_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatGroupByEmpty() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions::default())?;
    t.assert_flat_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatGroupByAsCallable() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        group_by: t.get_group().to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_grouped_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatGroupByAsCallableReturnsArray() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_view(&ViewOptions {
        preferred_choices: Value::from(arr![]),
        group_by: t.get_group_array().to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_grouped_view_with_choice_duplication(view);
    Ok(())
}

#[test]
fn testCreateViewFlatGroupByObjectThatCanBeCastToString() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        group_by: t.get_group_as_object().to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_grouped_view(view);
    Ok(())
}

/// `array_values($groups)`: the label and the choices of each group.
fn groups(groups: &PhpArray) -> Vec<(Value, PhpArray)> {
    groups
        .values()
        .map(|group| {
            let group = group
                .as_object()
                .and_then(|object| object.downcast_ref::<ChoiceGroupView>())
                .expect("a ChoiceGroupView");
            (group.label.clone(), group.choices.clone())
        })
        .collect()
}

/// `$label->getMessage()` of a `TranslatableMessage`.
#[track_caller]
fn assert_message(message: &str, label: &Value) {
    let label = TranslatableMessage::of(label).expect("a TranslatableMessage");
    assert_eq!(
        &php2rs_compatibility_tools::value::PhpString::from(message),
        label.get_message()
    );
}

#[test]
fn testCreateViewFlatGroupByTranslatableMessageDoesntCastItToString() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        group_by: t.get_group_as_translatable_message().to_value(),
        ..ViewOptions::default()
    })?;
    let views = |indices: &[i64]| {
        let all = t.flat(["0", "1", "2", "3"]);
        indices
            .iter()
            .filter_map(|index| {
                let key = php2rs_compatibility_tools::value::Key::Int(*index);
                all.get(&key).cloned().map(|view| (key, view))
            })
            .collect::<PhpArray>()
    };

    let all = groups(&view.choices);
    let [(label1, choices1), (label2, choices2)] = all.as_slice() else {
        panic!("{all:?} are not two groups");
    };
    assert_message("group.1", label1);
    let label = TranslatableMessage::of(label1).expect("a TranslatableMessage");
    assert_same(&arr!["%param%" => "value"], label.get_parameters());
    assert_equals(&Value::from(views(&[0, 1])), &Value::from(choices1.clone()));
    assert_message("group.2", label2);
    assert_equals(&Value::from(views(&[2, 3])), &Value::from(choices2.clone()));

    let preferred = groups(&view.preferred_choices);
    let [(_, choices1), (_, choices2)] = preferred.as_slice() else {
        panic!("{preferred:?} are not two groups");
    };
    assert_equals(&Value::from(views(&[1])), &Value::from(choices1.clone()));
    assert_equals(&Value::from(views(&[2])), &Value::from(choices2.clone()));
    Ok(())
}

#[test]
fn testCreateViewFlatGroupByTranslatableInterfaceDoesntCastItToString() -> Result<(), Error> {
    let t = set_up()?;
    let group = Value::new_object(AnonymousTranslatable);
    let returned = group.clone();
    let view = t.create_view(&ViewOptions {
        preferred_choices: Value::from(arr![]),
        group_by: callable(move |_| returned.clone()).to_value(),
        ..ViewOptions::default()
    })?;

    let all = groups(&view.choices);
    let [(label, choices)] = all.as_slice() else {
        panic!("{all:?} is not one group");
    };
    assert!(group.identical(label));
    assert_eq!(4, choices.len());
    Ok(())
}

#[test]
fn testCreateViewFlatGroupByTranslatableMessageDoesNotCollideWithStringGroupKeys()
-> Result<(), Error> {
    let t = set_up()?;
    let obj1 = t.obj1.clone();
    let view = t.create_view(&ViewOptions {
        preferred_choices: Value::from(arr![]),
        group_by: callable(move |a| {
            if obj1.identical(&arg(a, 0)) {
                Value::from("\u{0}1")
            } else {
                TranslatableMessage::new("group.opaque", arr![], None).value()
            }
        })
        .to_value(),
        ..ViewOptions::default()
    })?;

    let all = groups(&view.choices);
    let [(label1, choices1), (label2, choices2)] = all.as_slice() else {
        panic!("{all:?} are not two groups");
    };
    assert!(is(label1, "\u{0}1"));
    assert_eq!(1, choices1.len());
    assert_message("group.opaque", label2);
    assert_eq!(3, choices2.len());
    Ok(())
}

#[test]
fn testCreateViewFlatGroupByAsClosure() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        group_by: t.get_group().to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_grouped_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatGroupByClosureReceivesKey() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        group_by: callable(|a| {
            let key = arg(a, 1);
            Value::from(if is(&key, "A") || is(&key, "B") {
                "Group 1"
            } else {
                "Group 2"
            })
        })
        .to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_grouped_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatGroupByClosureReceivesValue() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        group_by: callable(|a| {
            let value = arg(a, 2);
            Value::from(if is(&value, "0") || is(&value, "1") {
                "Group 1"
            } else {
                "Group 2"
            })
        })
        .to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_grouped_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatAttrAsArray() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        attr: Value::from(arr![
            "B" => arr!["attr1" => "value1"],
            "C" => arr!["attr2" => "value2"],
        ]),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_attr(view);
    Ok(())
}

#[test]
fn testCreateViewFlatAttrEmpty() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        attr: Value::from(arr![]),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatAttrAsCallable() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        attr: property_of("attr").to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_attr(view);
    Ok(())
}

#[test]
fn testCreateViewFlatAttrAsClosure() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        attr: property_of("attr").to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_attr(view);
    Ok(())
}

/// `match ($x) { 'k' => [...], ..., default => [] }`.
fn match_arrays(x: &Value, cases: &[(&str, PhpArray)]) -> Value {
    cases.iter().find(|(case, _)| is(x, case)).map_or_else(
        || Value::from(arr![]),
        |(_, result)| Value::from(result.clone()),
    )
}

#[test]
fn testCreateViewFlatAttrClosureReceivesKey() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        attr: callable(|a| {
            match_arrays(
                &arg(a, 1),
                &[
                    ("B", arr!["attr1" => "value1"]),
                    ("C", arr!["attr2" => "value2"]),
                ],
            )
        })
        .to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_attr(view);
    Ok(())
}

#[test]
fn testCreateViewFlatAttrClosureReceivesValue() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        attr: callable(|a| {
            match_arrays(
                &arg(a, 2),
                &[
                    ("1", arr!["attr1" => "value1"]),
                    ("2", arr!["attr2" => "value2"]),
                ],
            )
        })
        .to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_attr(view);
    Ok(())
}

/// The label of the first choice view.
fn first_label(view: &ChoiceListView) -> Value {
    view.choices
        .get(&php2rs_compatibility_tools::value::Key::Int(0))
        .and_then(Value::as_object)
        .and_then(|o| o.downcast_ref::<ChoiceView>())
        .map_or(Value::Null, |view| view.label.clone())
}

#[test]
fn testPassTranslatableMessageAsLabelDoesntCastItToString() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_view(&ViewOptions {
        preferred_choices: Value::from(list![t.obj1.clone()]),
        label: callable(|_| {
            TranslatableMessage::new("my_message", arr!["param1" => "value1"], None).value()
        })
        .to_value(),
        ..ViewOptions::default()
    })?;

    let label = TranslatableMessage::of(&first_label(&view));
    assert!(label.is_some(), "not a TranslatableMessage");
    if let Some(label) = label {
        assert_eq!(
            &php2rs_compatibility_tools::value::PhpString::from("my_message"),
            label.get_message()
        );
        assert!(
            label
                .get_parameters()
                .contains_key(&php2rs_compatibility_tools::value::Key::from("param1"))
        );
    }
    Ok(())
}

/// `new class implements TranslatableInterface { ... }`.
#[derive(Debug)]
struct AnonymousTranslatable;

impl PhpObject for AnonymousTranslatable {
    fn class(&self) -> &'static str {
        "TranslatableInterface@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(self.class())
            || class
                .trim_start_matches('\\')
                .eq_ignore_ascii_case("Symfony\\Contracts\\Translation\\TranslatableInterface")
    }
}

#[test]
fn testPassTranslatableInterfaceAsLabelDoesntCastItToString() -> Result<(), Error> {
    let t = set_up()?;
    let message = Value::new_object(AnonymousTranslatable);
    let returned = message.clone();
    let view = t.create_view(&ViewOptions {
        preferred_choices: Value::from(list![t.obj1.clone()]),
        label: callable(move |_| returned.clone()).to_value(),
        ..ViewOptions::default()
    })?;

    assert!(message.identical(&first_label(&view)));
    Ok(())
}

#[test]
fn testCreateViewFlatLabelTranslationParametersAsArray() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        label_translation_parameters: Value::from(arr![
            "D" => arr!["%placeholder1%" => "value1"],
        ]),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_label_translation_parameters(view);
    Ok(())
}

#[test]
fn testCreateViewFlatlabelTranslationParametersEmpty() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        label_translation_parameters: Value::from(arr![]),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view(view);
    Ok(())
}

#[test]
fn testCreateViewFlatlabelTranslationParametersAsCallable() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        label_translation_parameters: property_of("labelTranslationParameters").to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_label_translation_parameters(view);
    Ok(())
}

#[test]
fn testCreateViewFlatlabelTranslationParametersAsClosure() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        label_translation_parameters: property_of("labelTranslationParameters").to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_label_translation_parameters(view);
    Ok(())
}

#[test]
fn testCreateViewFlatlabelTranslationParametersClosureReceivesKey() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        label_translation_parameters: callable(|a| {
            match_arrays(&arg(a, 1), &[("D", arr!["%placeholder1%" => "value1"])])
        })
        .to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_label_translation_parameters(view);
    Ok(())
}

#[test]
fn testCreateViewFlatlabelTranslationParametersClosureReceivesValue() -> Result<(), Error> {
    let t = set_up()?;
    let view = t.create_preferred_view(ViewOptions {
        label_translation_parameters: callable(|a| {
            match_arrays(&arg(a, 2), &[("3", arr!["%placeholder1%" => "value1"])])
        })
        .to_value(),
        ..ViewOptions::default()
    })?;
    t.assert_flat_view_with_label_translation_parameters(view);
    Ok(())
}
