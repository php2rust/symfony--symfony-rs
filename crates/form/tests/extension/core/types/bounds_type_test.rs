//! Port of Extension/Core/Type/BoundsTypeTest.php, with the tests it
//! inherits from `BaseTypeTestCase`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/BoundsTypeTest.php

use std::sync::Once;

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::FormRef;
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    bounds_type, choice_type, date_type, enum_type, form_type, integer_type, money_type,
};
use php2rs_rustfony_form::form_view::FormViewRef;
use symfony_php_classes::{Body, UserClass};

use super::base_type_test_case::{self as base, Case, assert_identical};
use crate::common::{assert_exception, property};
use crate::fixtures::classes::{self, assert_object_equals};
use crate::fixtures::enums::{self, SUIT, case, suit_cases};

const CASE: Case = Case::new(bounds_type::CLASS);

const INVALID_OPTIONS: &str =
    "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException";
const LOWER_BOUND: &str = "The lower bound must not be greater than the upper bound.";

const RANGE: &str = "Symfony\\Component\\Form\\Tests\\Extension\\Core\\Type\\BoundsTypeRange";
const LIMITS: &str = "Symfony\\Component\\Form\\Tests\\Extension\\Core\\Type\\BoundsTypeLimits";

/// `class $class { public function __construct(public ?int $first = null,
/// public ?int $second = null) {} }`.
fn declare_pair(class: &str, names: [&str; 2]) {
    let mut info = ClassInfo::new(class);
    let mut constructor = MethodInfo::new("__construct");
    for name in names {
        info = info.property(PropertyInfo::new(name).typed("?int"));
        constructor =
            constructor.parameter(ParameterInfo::new(name).typed("?int").optional(Value::Null));
    }
    classes::declare(
        UserClass::new(info.method(constructor))
            .body("__construct", Body::rust(|_, _| Ok(Value::Null))),
        &names,
    );
}

/// `new $class(...$arguments)` of the two classes of this test.
fn new(class: &str, arguments: PhpArray) -> Value {
    load_classes();
    classes::new(class, arguments)
}

fn load_classes() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        declare_pair(RANGE, ["from", "to"]);
        declare_pair(LIMITS, ["min", "max"]);
    });
}

fn create(data: Value, options: PhpArray) -> Result<FormRef, Error> {
    load_classes();
    enums::register();
    base::factory().create(CASE.tested_type, data, options)
}

/// `create(TESTED_TYPE, null, $options)->createView()`.
fn create_view(options: PhpArray) -> Result<FormViewRef, Error> {
    create(Value::Null, options)?.create_view(None)
}

/// `['from' => $from, 'to' => $to]`.
fn bounds(from: impl Into<Value>, to: impl Into<Value>) -> PhpArray {
    arr!["from" => from.into(), "to" => to.into()]
}

/// The form with `options`, submitted with two bounds.
fn submitted(
    options: PhpArray,
    from: impl Into<Value>,
    to: impl Into<Value>,
) -> Result<FormRef, Error> {
    let form = create(Value::Null, options)?;
    submit(&form, from, to)?;
    Ok(form)
}

fn submit(form: &FormRef, from: impl Into<Value>, to: impl Into<Value>) -> Result<(), Error> {
    form.submit(Value::from(bounds(from, to)), true)?;
    Ok(())
}

#[track_caller]
fn assert_data(expected: PhpArray, form: &FormRef) -> Result<(), Error> {
    assert_identical(&Value::from(expected), &form.get_data()?);
    Ok(())
}

/// The message templates of the errors of a bound, or of the range.
fn templates(form: &FormRef, bound: Option<&str>) -> Result<Vec<String>, Error> {
    let form = match bound {
        Some(bound) => form.get(bound)?,
        None => FormRef::clone(form),
    };
    Ok(form
        .get_errors(false, true)?
        .iter()
        .filter_map(|item| item.error())
        .map(|error| error.get_message_template().to_owned())
        .collect())
}

/// `assertCount(0, $form->getErrors(true))`.
#[track_caller]
fn assert_no_errors(form: &FormRef) -> Result<(), Error> {
    assert_eq!(0, form.get_errors(true, true)?.count());
    Ok(())
}

/// `range($first, $last)`.
fn range(first: i64, last: i64) -> PhpArray {
    PhpArray::list((first..=last).map(Value::from))
}

/// `['year' => $year, 'month' => $month, 'day' => $day]`.
fn date(year: &str, month: &str, day: &str) -> PhpArray {
    arr!["year" => year, "month" => month, "day" => day]
}

/// `['type' => IntegerType::class, 'compare' => true]`.
fn compared_integers() -> PhpArray {
    arr!["type" => integer_type::CLASS, "compare" => true]
}

#[test]
fn testSubmitBothBounds() -> Result<(), Error> {
    let form = submitted(PhpArray::new(), "a", "z")?;

    assert_data(bounds("a", "z"), &form)?;
    assert_identical(&Value::from("a"), &form.get("from")?.get_data()?);
    assert_identical(&Value::from("z"), &form.get("to")?.get_data()?);
    Ok(())
}

#[test]
fn testInnerTypeIsUsedForBothBounds() -> Result<(), Error> {
    let form = submitted(arr!["type" => integer_type::CLASS], "18", "120")?;

    assert_data(bounds(18_i64, 120_i64), &form)
}

#[test]
fn testChoiceInnerTypeRendersTwoSelects() -> Result<(), Error> {
    let mut ages = PhpArray::new();
    for age in 18..=25_i64 {
        ages.insert(Key::Int(age), Value::Int(age));
    }

    let view = create(
        Value::from(bounds(20_i64, 24_i64)),
        arr!["type" => choice_type::CLASS, "options" => arr!["choices" => ages]],
    )?
    .create_view(None)?;

    for (name, value) in [("from", "20"), ("to", "24")] {
        let bound = base::child(&view, name);
        let choices = bound.var("choices");
        assert_eq!(Some(8), choices.as_array().map(PhpArray::len));
        assert_identical(&Value::from(value), &bound.var("value"));
    }
    Ok(())
}

#[test]
fn testOptionsArePassedToBothBounds() -> Result<(), Error> {
    let view =
        create_view(arr!["type" => money_type::CLASS, "options" => arr!["currency" => "EUR"]])?;

    // the exact pattern depends on the default locale, both bounds share it
    let pattern = base::child(&view, "from").var("money_pattern");
    let text = pattern.to_php_string().unwrap_or_default();
    assert!(text.to_string_lossy().contains('€'));
    assert_identical(&pattern, &base::child(&view, "to").var("money_pattern"));
    Ok(())
}

/// `assertSame($expected, $view[$bound]->vars[$name])` of both bounds.
#[track_caller]
fn assert_vars(view: &FormViewRef, name: &str, from: impl Into<Value>, to: impl Into<Value>) {
    assert_identical(&from.into(), &base::child(view, "from").var(name));
    assert_identical(&to.into(), &base::child(view, "to").var(name));
}

#[test]
fn testBoundOptionsOverrideSharedOptions() -> Result<(), Error> {
    let view = create_view(arr![
        "options" => arr!["label" => "shared"],
        "from_options" => arr!["label" => "label.from"],
        "to_options" => arr!["label" => "label.to"],
    ])?;

    assert_vars(&view, "label", "label.from", "label.to");
    Ok(())
}

#[test]
fn testBoundOptionsAreIndependent() -> Result<(), Error> {
    let view = create_view(arr!["from_options" => arr!["label" => "label.from"]])?;

    assert_vars(&view, "label", "label.from", Value::Null);
    Ok(())
}

#[test]
fn testRequiredIsPassedToBounds() -> Result<(), Error> {
    let view = create_view(arr!["required" => false])?;

    assert_vars(&view, "required", false, false);
    Ok(())
}

#[test]
fn testTranslationDomainIsPassedToBounds() -> Result<(), Error> {
    let view = create_view(arr!["translation_domain" => "forms"])?;

    assert_vars(&view, "translation_domain", "forms", "forms");
    Ok(())
}

#[test]
fn testABoundReportsItsOwnErrors() -> Result<(), Error> {
    let form = submitted(arr!["type" => integer_type::CLASS], "not a number", "120")?;

    assert!(!form.is_valid()?);
    assert_eq!(Vec::<String>::new(), templates(&form, None)?);
    assert_eq!(Vec::<String>::new(), templates(&form, Some("to"))?);
    // the message of the inner type, not one the range makes up for it
    assert_eq!(
        vec!["Please enter an integer."],
        templates(&form, Some("from"))?
    );
    Ok(())
}

#[test]
fn testInvalidMessageCanBeOverriddenForBothBounds() -> Result<(), Error> {
    let message = "Please enter a valid age range.";
    let form = submitted(
        arr!["type" => integer_type::CLASS, "options" => arr!["invalid_message" => message]],
        "not a number",
        "not a number either",
    )?;

    assert_eq!(vec![message], templates(&form, Some("from"))?);
    assert_eq!(vec![message], templates(&form, Some("to"))?);
    Ok(())
}

#[test]
fn testErrorBubblingCanBeTurnedOnPerBound() -> Result<(), Error> {
    let form = submitted(
        arr!["type" => integer_type::CLASS, "options" => arr!["error_bubbling" => true]],
        "not a number",
        "120",
    )?;

    assert_eq!(Vec::<String>::new(), templates(&form, Some("from"))?);
    assert_eq!(1, templates(&form, None)?.len());
    Ok(())
}

#[test]
fn testACompoundInnerTypeDoesNotBubbleItsErrorsToTheRange() -> Result<(), Error> {
    // FormType bubbles the errors of a compound form by default, which would move them
    // to the range, away from the bound they are about
    let form = create(Value::Null, arr!["type" => form_type::CLASS])?;

    assert!(!form.get("from")?.get_config().get_error_bubbling());
    assert!(!form.get("to")?.get_config().get_error_bubbling());
    Ok(())
}

/// A choice `DateType` with string data.
fn string_dates() -> PhpArray {
    arr![
        "type" => date_type::CLASS,
        "options" => arr!["widget" => "choice", "input" => "string", "years" => range(1970, 2000)],
    ]
}

#[test]
fn testCompoundInnerType() -> Result<(), Error> {
    let form = submitted(
        string_dates(),
        date("1980", "1", "15"),
        date("1995", "12", "31"),
    )?;

    assert!(form.is_synchronized());
    assert_data(bounds("1980-01-15", "1995-12-31"), &form)
}

#[test]
fn testCompoundInnerTypeKeepsItsOwnEmptyData() -> Result<(), Error> {
    // the bounds keep the empty data of the inner type, which is [] when that type is compound
    let form = create(Value::Null, string_dates())?;

    for bound in ["from", "to"] {
        assert_identical(
            &Value::from(PhpArray::new()),
            &form.get(bound)?.get_config().get_empty_data(),
        );
    }

    form.submit(Value::Null, true)?;

    assert!(form.is_synchronized());
    assert!(form.get_data()?.is_null());
    Ok(())
}

#[test]
fn testEmptyDataCascadesToBounds() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["type" => integer_type::CLASS, "empty_data" => arr!["from" => "18"]],
    )?;

    assert_identical(
        &Value::from("18"),
        &form.get("from")?.get_config().get_empty_data(),
    );

    submit(&form, "", "")?;

    // the bound the parent says nothing about falls back to the inner type
    assert_data(bounds(18_i64, Value::Null), &form)
}

#[test]
fn testInvalidTypeOption() {
    assert_exception(
        INVALID_OPTIONS,
        create(Value::Null, arr!["type" => 123_i64]).map(|_| ()),
    );
}

#[test]
fn testInvalidBoundOptions() {
    assert_exception(
        INVALID_OPTIONS,
        create(Value::Null, arr!["from_options" => "label.from"]).map(|_| ()),
    );
}

#[test]
fn testTheTypeCannotBeMadeSimple() {
    assert_exception(
        INVALID_OPTIONS,
        create(Value::Null, arr!["compound" => false]).map(|_| ()),
    );
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    // without a view transformer the empty range does not rewrite the view data
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::Null)
}

/// `['type' => IntegerType::class, 'data_class' => $class]`.
fn mapped(class: &str) -> PhpArray {
    arr!["type" => integer_type::CLASS, "data_class" => class]
}

#[test]
fn testMapsToAnObject() -> Result<(), Error> {
    let form = create(new(RANGE, list![1_i64, 9_i64]), mapped(RANGE))?;

    submit(&form, "2", "8")?;

    assert_object_equals(&new(RANGE, list![2_i64, 8_i64]), &form.get_data()?);
    Ok(())
}

#[test]
fn testMapsToAnObjectWhenTheInitialDataIsNull() -> Result<(), Error> {
    // the empty data the range is mapped onto is the one FormType derives from
    // "data_class", not an array
    let form = submitted(mapped(RANGE), "2", "8")?;

    assert_object_equals(&new(RANGE, list![2_i64, 8_i64]), &form.get_data()?);
    Ok(())
}

#[test]
fn testBoundsReachOtherPropertiesThroughPropertyPath() -> Result<(), Error> {
    let mut options = mapped(LIMITS);
    options.insert("from_options", Value::from(arr!["property_path" => "min"]));
    options.insert("to_options", Value::from(arr!["property_path" => "max"]));
    let form = create(new(LIMITS, list![1_i64, 9_i64]), options)?;

    assert_identical(&Value::from("1"), &form.get("from")?.get_view_data()?);
    assert_identical(&Value::from("9"), &form.get("to")?.get_view_data()?);

    submit(&form, "2", "8")?;

    let limits = form.get_data()?;
    assert_identical(&Value::Int(2), &property(&limits, "min"));
    assert_identical(&Value::Int(8), &property(&limits, "max"));
    Ok(())
}

#[test]
fn testKeysTheTypeKnowsNothingAboutSurviveARoundTrip() -> Result<(), Error> {
    let form = create(
        Value::from(arr!["from" => 1_i64, "to" => 9_i64, "label" => "shipping"]),
        arr!["type" => integer_type::CLASS],
    )?;

    submit(&form, "2", "8")?;

    assert_data(
        arr!["from" => 2_i64, "to" => 8_i64, "label" => "shipping"],
        &form,
    )
}

#[test]
fn testSubmitEmptyBoundsRevertsToNull() -> Result<(), Error> {
    let form = submitted(arr!["type" => integer_type::CLASS], "", "")?;

    assert!(form.get_data()?.is_null());
    assert!(form.get_norm_data()?.is_null());
    assert!(form.get_view_data()?.is_null());
    Ok(())
}

#[test]
fn testSubmitEmptyBoundsKeepsTheObject() -> Result<(), Error> {
    let range = new(RANGE, list![1_i64, 9_i64]);
    let form = create(range.clone(), mapped(RANGE))?;

    submit(&form, "", "")?;

    assert_identical(&range, &form.get_data()?);
    assert!(property(&range, "from").is_null());
    assert!(property(&range, "to").is_null());
    Ok(())
}

#[test]
fn testSubmitEmptyBoundsFollowsTheEmptyDataOfTheDataClass() -> Result<(), Error> {
    let form = submitted(mapped(RANGE), "", "")?;

    assert_object_equals(&new(RANGE, PhpArray::new()), &form.get_data()?);

    let mut options = mapped(RANGE);
    options.insert("required", Value::Bool(false));
    let form = submitted(options, "", "")?;

    assert!(form.get_data()?.is_null());
    Ok(())
}

#[test]
fn testSubmitHalfOpenRangeIsKept() -> Result<(), Error> {
    let form = submitted(arr!["type" => integer_type::CLASS], "18", "")?;

    assert_data(bounds(18_i64, Value::Null), &form)
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["type" => integer_type::CLASS, "empty_data" => bounds("18", "120")],
    )?;

    form.submit(Value::Null, true)?;

    assert_data(bounds(18_i64, 120_i64), &form)
}

#[test]
fn testOrderingIsNotCheckedByDefault() -> Result<(), Error> {
    assert_no_errors(&submitted(
        arr!["type" => integer_type::CLASS],
        "120",
        "18",
    )?)
}

#[test]
fn testCompareReportsOutOfOrderBoundsOnTheLowerBound() -> Result<(), Error> {
    let form = submitted(compared_integers(), "120", "18")?;

    assert!(!form.is_valid()?);
    assert_eq!(Vec::<String>::new(), templates(&form, None)?);
    assert_eq!(Vec::<String>::new(), templates(&form, Some("to"))?);
    assert_eq!(vec![LOWER_BOUND], templates(&form, Some("from"))?);
    Ok(())
}

#[test]
fn testCompareLeavesAnOrderedRangeAlone() -> Result<(), Error> {
    assert_no_errors(&submitted(compared_integers(), "18", "120")?)
}

#[test]
fn testCompareAcceptsEqualBounds() -> Result<(), Error> {
    assert_no_errors(&submitted(compared_integers(), "18", "18")?)
}

#[test]
fn testCompareLeavesAHalfOpenRangeAlone() -> Result<(), Error> {
    let form = submitted(compared_integers(), "120", "")?;

    assert_no_errors(&form)?;
    assert_data(bounds(120_i64, Value::Null), &form)
}

#[test]
fn testCompareLeavesABoundThatFailedToTransformAlone() -> Result<(), Error> {
    let form = submitted(compared_integers(), "not a number", "18")?;

    // the bound already reports the transformation failure, nothing is added on top of it
    assert_eq!(
        vec!["Please enter an integer."],
        templates(&form, Some("from"))?
    );
    Ok(())
}

#[test]
fn testCompareOrdersDates() -> Result<(), Error> {
    let form = submitted(
        arr![
            "type" => date_type::CLASS,
            "options" => arr!["widget" => "choice", "years" => range(1970, 2000)],
            "compare" => true,
        ],
        date("1995", "12", "31"),
        date("1980", "1", "15"),
    )?;

    assert_eq!(1, templates(&form, Some("from"))?.len());
    Ok(())
}

/// `['type' => EnumType::class, 'options' => ['class' => Suit::class], 'compare' => true]`.
fn compared_suits() -> PhpArray {
    arr!["type" => enum_type::CLASS, "options" => arr!["class" => SUIT], "compare" => true]
}

/// `Suit::Clubs` and `Suit::Hearts` are out of order.
#[track_caller]
fn assert_suits_out_of_order(form: &FormRef) -> Result<(), Error> {
    assert_data(
        bounds(case(suit_cases, "Clubs"), case(suit_cases, "Hearts")),
        form,
    )?;
    assert_eq!(1, templates(form, Some("from"))?.len());
    Ok(())
}

#[test]
fn testCompareOrdersEnumsByTheirDeclarationOrder() -> Result<(), Error> {
    // Suit is declared Hearts, Diamonds, Clubs, Spades, an order its backing values do not follow
    assert_suits_out_of_order(&submitted(compared_suits(), "C", "H")?)
}

#[test]
fn testCompareLeavesEnumsInDeclarationOrderAlone() -> Result<(), Error> {
    // ordered by declaration, although "H" is greater than "C" as a string
    assert_no_errors(&submitted(compared_suits(), "H", "C")?)
}

#[test]
fn testCompareOrdersEnumsWhateverTheInnerTypeIs() -> Result<(), Error> {
    // the ordering follows the submitted data, not the inner type: a ChoiceType
    // listing enum cases is ordered the same way EnumType is
    let read = |name: &'static str| {
        Callable::new(move |arguments| {
            let suit = arguments.first().cloned().unwrap_or_default();
            Ok(property(&suit, name))
        })
        .to_value()
    };
    assert_suits_out_of_order(&submitted(
        arr![
            "type" => choice_type::CLASS,
            "options" => arr![
                "choices" => PhpArray::list(suit_cases()),
                "choice_value" => read("value"),
                "choice_label" => read("name"),
            ],
            "compare" => true,
        ],
        "C",
        "H",
    )?)
}

#[test]
fn testCompareMessageCanBeCustomized() -> Result<(), Error> {
    let message = "The minimum age must not be greater than the maximum one.";
    let mut options = compared_integers();
    options.insert("compare_message", Value::from(message));
    let form = submitted(options, "120", "18")?;

    assert_eq!(vec![message], templates(&form, Some("from"))?);
    Ok(())
}

#[test]
fn testCompareWithACallable() -> Result<(), Error> {
    // an inner type the component cannot order on its own: the shortest string comes first
    let length = |value: &Value| value.to_php_string().map_or(0, |text| text.len());
    let compare = Callable::new(move |arguments| match arguments {
        [from, to, ..] => Ok(Value::Int(length(from).cmp(&length(to)) as i64)),
        _ => Ok(Value::Null),
    });
    let form = submitted(arr!["compare" => compare.to_value()], "zzz", "a")?;

    assert_eq!(1, templates(&form, Some("from"))?.len());
    Ok(())
}

#[test]
fn testCompareOrdersDatesWhateverTheInputOptionIs() -> Result<(), Error> {
    // the bounds reach the comparison as dates, not as the "d/m/Y" strings the
    // model holds, which would sort 31/12/1980 after 15/01/1995
    let form = submitted(
        arr![
            "type" => date_type::CLASS,
            "options" => arr![
                "widget" => "choice",
                "years" => range(1970, 2000),
                "input" => "string",
                "input_format" => "d/m/Y",
            ],
            "compare" => true,
        ],
        date("1980", "12", "31"),
        date("1995", "1", "15"),
    )?;

    assert_data(bounds("31/12/1980", "15/01/1995"), &form)?;
    assert_no_errors(&form)
}

#[test]
fn testCompareThrowsForBoundsItCannotOrderOnItsOwn() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "type" => choice_type::CLASS,
            "options" => arr!["choices" => arr!["a" => "a", "b" => "b"], "multiple" => true],
            "compare" => true,
        ],
    )?;

    let error = submit(&form, list!["a", "b"], list!["a"]).expect_err("a LogicException");
    assert!(error.is_a("Symfony\\Component\\Form\\Exception\\LogicException"));
    assert_eq!(
        "The \"compare\" option cannot order bounds of type \"array\", pass a callable comparing them instead.",
        error.message
    );
    Ok(())
}

#[test]
fn testInvalidCompareOption() {
    assert_exception(
        INVALID_OPTIONS,
        create(Value::Null, arr!["compare" => "yes"]).map(|_| ()),
    );
}

#[test]
fn testPassDisabledAsOption() -> Result<(), Error> {
    base::test_pass_disabled_as_option(&CASE)
}

#[test]
fn testPassIdAndNameToView() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithParent() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view_with_parent(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithGrandParent() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view_with_grand_parent(&CASE)
}

#[test]
fn testPassTranslationDomainToView() -> Result<(), Error> {
    base::test_pass_translation_domain_to_view(&CASE)
}

#[test]
fn testInheritTranslationDomainFromParent() -> Result<(), Error> {
    base::test_inherit_translation_domain_from_parent(&CASE)
}

#[test]
fn testPreferOwnTranslationDomain() -> Result<(), Error> {
    base::test_prefer_own_translation_domain(&CASE)
}

#[test]
fn testDefaultTranslationDomain() -> Result<(), Error> {
    base::test_default_translation_domain(&CASE)
}

#[test]
fn testPassLabelTranslationParametersToView() -> Result<(), Error> {
    base::test_pass_label_translation_parameters_to_view(&CASE)
}

#[test]
fn testPassAttrTranslationParametersToView() -> Result<(), Error> {
    base::test_pass_attr_translation_parameters_to_view(&CASE)
}

#[test]
fn testInheritLabelTranslationParametersFromParent() -> Result<(), Error> {
    base::test_inherit_label_translation_parameters_from_parent(&CASE)
}

#[test]
fn testInheritAttrTranslationParametersFromParent() -> Result<(), Error> {
    base::test_inherit_attr_translation_parameters_from_parent(&CASE)
}

#[test]
fn testPreferOwnLabelTranslationParameters() -> Result<(), Error> {
    base::test_prefer_own_label_translation_parameters(&CASE)
}

#[test]
fn testPreferOwnAttrTranslationParameters() -> Result<(), Error> {
    base::test_prefer_own_attr_translation_parameters(&CASE)
}

#[test]
fn testDefaultLabelTranslationParameters() -> Result<(), Error> {
    base::test_default_label_translation_parameters(&CASE)
}

#[test]
fn testDefaultAttrTranslationParameters() -> Result<(), Error> {
    base::test_default_attr_translation_parameters(&CASE)
}

#[test]
fn testPassLabelToView() -> Result<(), Error> {
    base::test_pass_label_to_view(&CASE)
}

#[test]
fn testPassMultipartFalseToView() -> Result<(), Error> {
    base::test_pass_multipart_false_to_view(&CASE)
}
