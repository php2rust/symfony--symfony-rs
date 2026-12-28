//! Port of Extension/Core/Type/ChoiceTypeSortChoicesTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/ChoiceTypeSortChoicesTest.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_form::abstract_extension::AbstractExtension;
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::choice_list::view::{ChoiceGroupView, ChoiceView};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::core_extension::CoreLoader;
use php2rs_rustfony_form::extension::core::types::{
    choice_type, collection_type, country_type, enum_type, form_type,
};
use php2rs_rustfony_form::form_builder_interface::BuilderChild;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_view::FormViewRef;
use php2rs_rustfony_form::{FormRef, forms};
use symfony_translation::{ArrayLoader, Translator};
use symfony_translation_contracts::TranslatorInterface;

use super::base_type_test_case::child;
use crate::common::{assert_exception, with_defaults};
use crate::fixtures::enums::{self, TRANSLATABLE_TEXT_ALIGN};

/// `setUp()`: `$this->translator` and `$this->factory`.
struct Test {
    translator: Arc<Translator>,
    factory: FormFactoryRef,
}

/// The factory of a `new CoreExtension(null, null, $translator)`.
fn factory(translator: Arc<dyn TranslatorInterface>) -> FormFactoryRef {
    forms::create_form_factory_builder()
        .add_extension(Arc::new(AbstractExtension::new(CoreLoader::new(
            None,
            None,
            Some(translator),
        ))))
        .get_form_factory()
}

fn set_up() -> Result<Test, Error> {
    let translator =
        Translator::new("fr", None, None, false, PhpArray::new()).map_err(Error::php)?;
    translator.add_loader("array", Arc::new(ArrayLoader));
    let messages = arr![
        "animal.bee" => "Abeille",
        "animal.bear" => "ours",
        "animal.zebra" => "Zèbre",
        "animal.summer" => "Été",
        "group.wild" => "Sauvage",
        "group.farm" => "Ferme",
        "group.pets" => "Animaux de compagnie",
        "level" => "Niveau %level%",
        "Left" => "Gauche",
        "Center" => "Centre",
        "Right" => "Droite",
    ];
    let animals = arr!["animal.bee" => "Zabeille", "animal.bear" => "Aours"];
    for (resource, domain) in [(messages, None), (animals, Some("animals"))] {
        translator
            .add_resource("array", Value::from(resource), "fr", domain)
            .map_err(Error::php)?;
    }
    let translator = Arc::new(translator);
    Ok(Test {
        factory: factory(Arc::clone(&translator) as _),
        translator,
    })
}

impl Test {
    /// `$this->factory->create(ChoiceType::class, null, $options)`.
    fn create(&self, options: PhpArray) -> Result<FormRef, Error> {
        self.factory
            .create(choice_type::CLASS, Value::Null, options)
    }

    /// The view of sorted `choices`, with `options`.
    fn sorted(&self, choices: PhpArray, options: PhpArray) -> Result<FormViewRef, Error> {
        self.create(with_defaults(
            options,
            &arr!["choices" => choices, "sort_choices" => true],
        ))?
        .create_view(None)
    }

    fn set_locale(&self, locale: &str) -> Result<(), Error> {
        self.translator.set_locale(locale).map_err(Error::php)
    }
}

/// `getAnimals()`.
fn animals() -> PhpArray {
    arr![
        "animal.zebra" => "zebra",
        "animal.summer" => "summer",
        "animal.bee" => "bee",
        "animal.bear" => "bear",
    ]
}

/// `['animal.bee' => 'bee', 'animal.bear' => 'bear']`.
fn bee_and_bear() -> PhpArray {
    arr!["animal.bee" => "bee", "animal.bear" => "bear"]
}

/// `['group.wild' => [...], 'group.farm' => [...]]`.
fn grouped_animals() -> PhpArray {
    arr![
        "group.wild" => arr!["animal.zebra" => "zebra", "animal.bear" => "bear"],
        "group.farm" => arr!["animal.summer" => "summer", "animal.bee" => "bee"],
    ]
}

/// `"$value"`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// A property of each `ChoiceView` of a list.
fn choice_views<T>(choices: &Value, read: impl Fn(&ChoiceView) -> T) -> Vec<T> {
    let Value::Array(choices) = choices else {
        panic!("{choices:?} is not an array");
    };
    choices
        .values()
        .map(|choice| {
            let view = choice
                .as_object()
                .and_then(|object| object.downcast_ref::<ChoiceView>());
            read(view.expect("a ChoiceView"))
        })
        .collect()
}

/// `getLabels($choices)`.
fn labels(choices: &Value) -> Vec<String> {
    choice_views(choices, |choice| text(&choice.label))
}

/// `assertSame($expected, $this->getLabels($view->vars['choices']))`.
#[track_caller]
fn assert_labels(expected: &[&str], view: &FormViewRef) {
    assert_eq!(expected, labels(&view.var("choices")));
}

/// `array_map(static fn (FormView $child) => $child->vars['label'], array_values($view->children))`.
fn child_labels(view: &FormViewRef) -> Vec<String> {
    view.children()
        .iter()
        .map(|(_, child)| text(&child.var("label")))
        .collect()
}

/// `array_keys($view->vars['choices'])`.
fn group_names(view: &FormViewRef) -> Vec<String> {
    match view.var("choices") {
        Value::Array(choices) => choices.keys().map(|key| text(&key.to_value())).collect(),
        other => panic!("{other:?} is not an array"),
    }
}

/// `$view->vars['choices'][$name]->choices`.
fn group_choices(view: &FormViewRef, name: &str) -> Value {
    let Value::Array(choices) = view.var("choices") else {
        panic!("no choices");
    };
    let group = choices.get(&name.into()).and_then(Value::as_object);
    let group = group.and_then(|group| group.downcast_ref::<ChoiceGroupView>());
    Value::from(group.expect("a ChoiceGroupView").choices.clone())
}

#[test]
fn testChoicesAreNotSortedByDefault() -> Result<(), Error> {
    let view = set_up()?
        .create(arr!["choices" => animals()])?
        .create_view(None)?;

    assert_labels(
        &["animal.zebra", "animal.summer", "animal.bee", "animal.bear"],
        &view,
    );
    Ok(())
}

/// The animals in the order of their French names.
const SORTED: [&str; 4] = ["animal.bee", "animal.summer", "animal.bear", "animal.zebra"];

#[test]
fn testChoicesAreSortedByTranslatedLabelWithLocaleCollation() -> Result<(), Error> {
    let view = set_up()?.sorted(animals(), PhpArray::new())?;

    // A byte comparison would give "Abeille", "Zèbre", "ours", "Été"
    assert_labels(&SORTED, &view);
    Ok(())
}

#[test]
fn testCollationFollowsTheTranslatorLocale() -> Result<(), Error> {
    let choices = arr!["Zorro" => "z", "Österreich" => "o", "Oslo" => "s"];
    let test = set_up()?;

    test.set_locale("de")?;
    let view = test.sorted(choices.clone(), PhpArray::new())?;
    assert_labels(&["Oslo", "Österreich", "Zorro"], &view);

    // In Swedish, "Ö" is a distinct letter sorted after "Z"
    test.set_locale("sv")?;
    let view = test.sorted(choices, PhpArray::new())?;
    assert_labels(&["Oslo", "Zorro", "Österreich"], &view);
    Ok(())
}

#[test]
fn testCollationFollowsTheChoiceTranslationLocale() -> Result<(), Error> {
    let test = set_up()?;
    test.set_locale("sv")?;
    let filter = Callable::new(|arguments| {
        let country = arguments.first().map_or_default(text);
        Ok(Value::Bool(["PT", "AT", "NZ"].contains(&country.as_str())))
    });

    let view = test
        .factory
        .create(
            country_type::CLASS,
            Value::Null,
            arr![
                "choice_translation_locale" => "de",
                "choice_filter" => filter.to_value(),
                "sort_choices" => true,
            ],
        )?
        .create_view(None)?;

    assert_labels(&["Neuseeland", "Österreich", "Portugal"], &view);
    Ok(())
}

#[test]
fn testNumbersAreComparedByTheirValue() -> Result<(), Error> {
    let view = set_up()?.sorted(
        arr!["Level 10" => 10_i64, "Level 2" => 2_i64, "Level 1" => 1_i64],
        arr!["choice_translation_domain" => false],
    )?;

    assert_labels(&["Level 1", "Level 2", "Level 10"], &view);
    Ok(())
}

#[test]
fn testCaseDoesNotTakePrecedenceOverLetters() -> Result<(), Error> {
    let view = set_up()?.sorted(
        arr!["cherry" => "c", "Banana" => "b", "apple" => "a"],
        arr!["choice_translation_domain" => false],
    )?;

    // A byte comparison would put "Banana" first
    assert_labels(&["apple", "Banana", "cherry"], &view);
    Ok(())
}

#[test]
fn testChoicesUseTheChoiceTranslationDomain() -> Result<(), Error> {
    let view = set_up()?.sorted(
        bee_and_bear(),
        arr!["choice_translation_domain" => "animals"],
    )?;

    assert_labels(&["animal.bear", "animal.bee"], &view);
    Ok(())
}

#[test]
fn testChoicesAreTranslatedWithTheirTranslationParameters() -> Result<(), Error> {
    let parameters = Callable::new(|arguments| {
        let choice = arguments.first().cloned().unwrap_or_default();
        Ok(Value::from(arr!["%level%" => choice]))
    });
    let view = set_up()?.sorted(
        list![10_i64, 2_i64, 1_i64],
        arr![
            "choice_label" => Callable::new(|_| Ok(Value::from("level"))).to_value(),
            "choice_translation_parameters" => parameters.to_value(),
        ],
    )?;

    assert_eq!(
        vec!["1", "2", "10"],
        choice_views(&view.var("choices"), |choice| {
            choice.value.to_string_lossy().into_owned()
        })
    );
    Ok(())
}

#[test]
fn testSameChoicesAreSortedAgainForAnotherTranslationDomain() -> Result<(), Error> {
    let test = set_up()?;

    let view = test.sorted(
        bee_and_bear(),
        arr!["choice_translation_domain" => "animals"],
    )?;
    assert_labels(&["animal.bear", "animal.bee"], &view);

    let view = test.sorted(bee_and_bear(), PhpArray::new())?;
    assert_labels(&["animal.bee", "animal.bear"], &view);
    Ok(())
}

/// The anonymous translator that counts its calls.
#[derive(Debug)]
struct CountingTranslator {
    calls: AtomicUsize,
    translator: Arc<Translator>,
}

impl TranslatorInterface for CountingTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.translator.trans(id, parameters, domain, locale)
    }

    fn get_locale(&self) -> String {
        self.translator.get_locale()
    }
}

#[test]
fn testChoicesSharedByCollectionEntriesAreTranslatedOnce() -> Result<(), Error> {
    let translator = Arc::new(CountingTranslator {
        calls: AtomicUsize::new(0),
        translator: set_up()?.translator,
    });

    let view = factory(Arc::clone(&translator) as _)
        .create(
            collection_type::CLASS,
            Value::from(list!["bee", "bear", "zebra"]),
            arr![
                "entry_type" => choice_type::CLASS,
                "entry_options" => arr!["choices" => animals(), "sort_choices" => true],
            ],
        )?
        .create_view(None)?;

    assert_eq!(4, translator.calls.load(Ordering::SeqCst));
    assert_eq!(3, view.count());
    for (_, entry) in view.children() {
        assert_labels(&SORTED, &entry);
    }
    Ok(())
}

#[test]
fn testChoicesUseTheTranslationDomainInheritedFromTheParent() -> Result<(), Error> {
    let builder = set_up()?.factory.create_named_builder(
        "parent",
        form_type::CLASS,
        Value::Null,
        arr!["translation_domain" => "animals"],
    )?;
    builder.add(
        BuilderChild::from("animal"),
        Some(choice_type::CLASS),
        arr!["choices" => bee_and_bear(), "sort_choices" => true],
    )?;
    let view = builder.get_form()?.create_view(None)?;

    assert_labels(&["animal.bear", "animal.bee"], &child(&view, "animal"));
    Ok(())
}

#[test]
fn testChoicesAreNotTranslatedWhenTranslationIsDisabled() -> Result<(), Error> {
    let view = set_up()?.sorted(animals(), arr!["choice_translation_domain" => false])?;

    assert_labels(
        &["animal.bear", "animal.bee", "animal.summer", "animal.zebra"],
        &view,
    );
    Ok(())
}

#[test]
fn testTranslatableLabelsAreSorted() -> Result<(), Error> {
    enums::register();
    let view = set_up()?
        .factory
        .create(
            enum_type::CLASS,
            Value::Null,
            arr!["class" => TRANSLATABLE_TEXT_ALIGN, "sort_choices" => true],
        )?
        .create_view(None)?;

    let names = choice_views(&view.var("choices"), |choice| {
        text(&crate::common::property(&choice.data, "name"))
    });
    assert_eq!(vec!["Center", "Right", "Left"], names);
    Ok(())
}

#[test]
fn testSortChoicesMustBeABoolean() -> Result<(), Error> {
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException",
        set_up()?
            .create(arr!["sort_choices" => Callable::new(|_| Ok(Value::Int(0))).to_value()])
            .map(|_| ()),
    );
    Ok(())
}

#[test]
fn testPreferredChoicesAreSortedSeparately() -> Result<(), Error> {
    let view = set_up()?.sorted(
        animals(),
        arr!["preferred_choices" => list!["zebra", "bear"]],
    )?;

    assert_eq!(
        vec!["animal.bear", "animal.zebra"],
        labels(&view.var("preferred_choices"))
    );
    assert_labels(&SORTED, &view);
    Ok(())
}

#[test]
fn testGroupsAndTheirChoicesAreSorted() -> Result<(), Error> {
    let view = set_up()?.sorted(grouped_animals(), PhpArray::new())?;

    assert_eq!(vec!["group.farm", "group.wild"], group_names(&view));
    assert_eq!(
        vec!["animal.bee", "animal.summer"],
        labels(&group_choices(&view, "group.farm"))
    );
    assert_eq!(
        vec!["animal.bear", "animal.zebra"],
        labels(&group_choices(&view, "group.wild"))
    );
    Ok(())
}

#[test]
fn testGroupsAreSortedByTheirTranslatedLabel() -> Result<(), Error> {
    let view = set_up()?.sorted(
        arr![
            "group.farm" => arr!["animal.bee" => "bee"],
            "group.pets" => arr!["animal.bear" => "bear"],
        ],
        PhpArray::new(),
    )?;

    assert_eq!(vec!["group.pets", "group.farm"], group_names(&view));
    Ok(())
}

#[test]
fn testEmptyChoiceStaysFirst() -> Result<(), Error> {
    let view = set_up()?.sorted(
        arr!["animal.zebra" => "zebra", "animal.summer" => "", "animal.bee" => "bee"],
        PhpArray::new(),
    )?;

    assert_labels(&["animal.summer", "animal.bee", "animal.zebra"], &view);
    Ok(())
}

#[test]
fn testExpandedChildrenFollowTheSortedChoices() -> Result<(), Error> {
    let view = set_up()?.sorted(
        animals(),
        arr!["expanded" => true, "required" => false, "placeholder" => "None"],
    )?;

    let names: Vec<String> = view.children().into_iter().map(|(name, _)| name).collect();
    assert_eq!(vec!["placeholder", "2", "1", "3", "0"], names);
    assert_eq!([&["None"], &SORTED[..]].concat(), child_labels(&view));
    Ok(())
}

#[test]
fn testExpandedChildrenWithPreferredChoicesAndGroupsFollowTheSortedChoices() -> Result<(), Error> {
    let view = set_up()?.sorted(
        grouped_animals(),
        arr![
            "preferred_choices" => list!["zebra"],
            "duplicate_preferred_choices" => false,
            "expanded" => true,
            "multiple" => true,
        ],
    )?;

    assert_eq!(
        vec!["animal.zebra", "animal.bee", "animal.summer", "animal.bear"],
        child_labels(&view)
    );
    Ok(())
}

#[test]
fn testSubmittingSortedExpandedChoices() -> Result<(), Error> {
    let form = set_up()?.create(arr![
        "choices" => animals(),
        "expanded" => true,
        "multiple" => true,
        "sort_choices" => true,
    ])?;

    form.create_view(None)?;
    form.submit(Value::from(list!["bee", "zebra"]), true)?;

    assert!(form.is_synchronized());
    assert!(Value::from(list!["zebra", "bee"]).identical(&form.get_data()?));
    Ok(())
}
