//! Port of Tests/Extension/FormExtensionFoundation6LayoutTest.php: the `foundation_6_layout.html.twig` layout (with the
//! `custom_widgets.html.twig` fixture theme), its own tests, and the
//! inherited tests over it.
//!
//! Generated from the PHP tests by a converter.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/FormExtensionFoundation6LayoutTest.php

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};

use super::form_layout_test_case::{CLASS_IS, Case, Layout};
use super::{abstract_div_layout_test_case, abstract_layout_test_case};

/// `getTemplatePaths()`, `getThemes()` and `getTwigGlobals()`.
const LAYOUT: Layout = Layout {
    templates: super::layout_templates,
    themes: &["foundation_6_layout.html.twig", "custom_widgets.html.twig"],
    globals: || {
        vec![
            ("global", Value::from("")),
            ("dynamic_template_name", Value::from("child_label")),
        ]
    },
    widget_class: CLASS_IS,
};

/// `setUp()`.
fn case() -> Case {
    Case::new(&LAYOUT)
}

#[test]
fn testButton() {
    let c = &case();
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/button[@type=\"button\"][@name=\"name\"][.=\"[trans]Name[/trans]\"][@class=\"my&class button\"]").unwrap();
}

#[test]
fn testButtonlabelWithoutTranslation() {
    let c = &case();
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
            Value::Null,
            php_array!["translation_domain" => false],
        )
        .unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        "/button[@type=\"button\"][@name=\"name\"][.=\"Name\"][@class=\"my&class button\"]",
    )
    .unwrap();
}

#[test]
fn testSubmit() {
    let c = &case();
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\SubmitType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        "/button[@type=\"submit\"][@name=\"name\"][@class=\"my&class button\"]",
    )
    .unwrap();
}

#[test]
fn testReset() {
    let c = &case();
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ResetType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        "/button[@type=\"reset\"][@name=\"name\"][@class=\"my&class button\"]",
    )
    .unwrap();
}

#[test]
fn testButtonAttributes() {
    let c = &case();
    let form = c.factory.create_named("button", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType", Value::Null, php_array!["disabled" => true, "attr" => php_array!["class" => "foobar", "data-foo" => "bar"]]).unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    // compare plain HTML to check the whitespace
    assert_eq!(
        "<button type=\"button\" id=\"button\" name=\"button\" disabled=\"disabled\" class=\"foobar button\" data-foo=\"bar\">[trans]Button[/trans]</button>",
        html
    );
}

#[test]
fn testButtonAttributeNameRepeatedIfTrue() {
    let c = &case();
    let form = c
        .factory
        .create_named(
            "button",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
            Value::Null,
            php_array!["attr" => php_array!["foo" => true]],
        )
        .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    // foo="foo"
    assert_eq!(
        "<button type=\"button\" id=\"button\" name=\"button\" foo=\"foo\" class=\"button\">[trans]Button[/trans]</button>",
        html
    );
}

#[test]
fn testCheckboxRowWithSwitch() {
    let c = &case();
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CheckboxType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    let html = c
        .render_row(
            &form.create_view(None).unwrap(),
            php_array!["attr" => php_array!["class" => "switch-input"]],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/label\n    [@for=\"name\"]\n    [.=\"[trans]Name[/trans]\"]\n/following-sibling::input\n    [@type=\"checkbox\"]\n    [@name=\"name\"]\n    [@class=\"switch-input\"]\n/following-sibling::label\n    [@class=\"switch-paddle\"]\n    [@for=\"name\"]\n", 1);
}

// The inherited tests.

#[test]
fn testRow() {
    abstract_div_layout_test_case::testRow(&case());
}

#[test]
fn testRowOverrideVariables() {
    abstract_div_layout_test_case::testRowOverrideVariables(&case());
}

#[test]
fn testRepeatedRow() {
    abstract_div_layout_test_case::testRepeatedRow(&case());
}

#[test]
fn testButtonRow() {
    abstract_div_layout_test_case::testButtonRow(&case());
}

#[test]
fn testRest() {
    abstract_div_layout_test_case::testRest(&case());
}

#[test]
fn testRestWithChildrenForms() {
    abstract_div_layout_test_case::testRestWithChildrenForms(&case());
}

#[test]
fn testRestAndRepeatedWithRow() {
    abstract_div_layout_test_case::testRestAndRepeatedWithRow(&case());
}

#[test]
fn testRestAndRepeatedWithRowPerChild() {
    abstract_div_layout_test_case::testRestAndRepeatedWithRowPerChild(&case());
}

#[test]
fn testRestAndRepeatedWithWidgetPerChild() {
    abstract_div_layout_test_case::testRestAndRepeatedWithWidgetPerChild(&case());
}

#[test]
fn testCollection() {
    abstract_div_layout_test_case::testCollection(&case());
}

#[test]
fn testCollectionWithAlternatingRowTypes() {
    abstract_div_layout_test_case::testCollectionWithAlternatingRowTypes(&case());
}

#[test]
fn testEmptyCollection() {
    abstract_div_layout_test_case::testEmptyCollection(&case());
}

#[test]
fn testCollectionRow() {
    abstract_div_layout_test_case::testCollectionRow(&case());
}

#[test]
fn testForm() {
    abstract_div_layout_test_case::testForm(&case());
}

#[test]
fn testFormWidget() {
    abstract_div_layout_test_case::testFormWidget(&case());
}

#[test]
fn testNestedFormError() {
    abstract_div_layout_test_case::testNestedFormError(&case());
}

#[test]
fn testRepeated() {
    abstract_div_layout_test_case::testRepeated(&case());
}

#[test]
fn testRepeatedWithCustomOptions() {
    abstract_div_layout_test_case::testRepeatedWithCustomOptions(&case());
}

#[test]
fn testSearchInputName() {
    abstract_div_layout_test_case::testSearchInputName(&case());
}

#[test]
fn testLabelHasNoId() {
    abstract_div_layout_test_case::testLabelHasNoId(&case());
}

#[test]
fn testLabelIsNotRenderedWhenSetToFalse() {
    abstract_div_layout_test_case::testLabelIsNotRenderedWhenSetToFalse(&case());
}

#[test]
fn testCollectionRowWithCustomBlock() {
    abstract_div_layout_test_case::testCollectionRowWithCustomBlock(&case());
}

#[test]
fn testChoiceRowWithCustomBlock() {
    abstract_div_layout_test_case::testChoiceRowWithCustomBlock(&case());
}

#[test]
fn testSingleChoiceExpandedWithLabelsAsFalse() {
    abstract_div_layout_test_case::testSingleChoiceExpandedWithLabelsAsFalse(&case());
}

#[test]
fn testSingleChoiceExpandedWithLabelsSetByCallable() {
    abstract_div_layout_test_case::testSingleChoiceExpandedWithLabelsSetByCallable(&case());
}

#[test]
fn testSingleChoiceExpandedWithLabelsSetFalseByCallable() {
    abstract_div_layout_test_case::testSingleChoiceExpandedWithLabelsSetFalseByCallable(&case());
}

#[test]
fn testMultipleChoiceExpandedWithLabelsAsFalse() {
    abstract_div_layout_test_case::testMultipleChoiceExpandedWithLabelsAsFalse(&case());
}

#[test]
fn testMultipleChoiceExpandedWithLabelsSetByCallable() {
    abstract_div_layout_test_case::testMultipleChoiceExpandedWithLabelsSetByCallable(&case());
}

#[test]
fn testMultipleChoiceExpandedWithLabelsSetFalseByCallable() {
    abstract_div_layout_test_case::testMultipleChoiceExpandedWithLabelsSetFalseByCallable(&case());
}

#[test]
fn testSingleChoiceWithoutDuplicatePreferredIsSelected() {
    abstract_div_layout_test_case::testSingleChoiceWithoutDuplicatePreferredIsSelected(&case());
}

#[test]
fn testSingleChoiceWithoutDuplicateNotPreferredIsSelected() {
    abstract_div_layout_test_case::testSingleChoiceWithoutDuplicateNotPreferredIsSelected(&case());
}

#[test]
fn testFormEndWithRest() {
    abstract_div_layout_test_case::testFormEndWithRest(&case());
}

#[test]
fn testFormEndWithoutRest() {
    abstract_div_layout_test_case::testFormEndWithoutRest(&case());
}

#[test]
fn testWidgetContainerAttributes() {
    abstract_div_layout_test_case::testWidgetContainerAttributes(&case());
}

#[test]
fn testWidgetContainerAttributeNameRepeatedIfTrue() {
    abstract_div_layout_test_case::testWidgetContainerAttributeNameRepeatedIfTrue(&case());
}

#[test]
fn testCsrf() {
    abstract_div_layout_test_case::testCsrf(&case());
}

#[test]
fn testThemeBlockInheritance() {
    abstract_div_layout_test_case::testThemeBlockInheritance(&case());
}

#[test]
fn testThemeInheritance() {
    abstract_div_layout_test_case::testThemeInheritance(&case());
}

#[test]
fn testLabel() {
    abstract_layout_test_case::testLabel(&case());
}

#[test]
fn testLabelWithoutTranslation() {
    abstract_layout_test_case::testLabelWithoutTranslation(&case());
}

#[test]
fn testLabelWithCustomTextPassedAsOption() {
    abstract_layout_test_case::testLabelWithCustomTextPassedAsOption(&case());
}

#[test]
fn testLabelWithCustomTextPassedDirectly() {
    abstract_layout_test_case::testLabelWithCustomTextPassedDirectly(&case());
}

#[test]
fn testLabelWithCustomTextPassedAsOptionAndDirectly() {
    abstract_layout_test_case::testLabelWithCustomTextPassedAsOptionAndDirectly(&case());
}

#[test]
fn testLabelDoesNotRenderFieldAttributes() {
    abstract_layout_test_case::testLabelDoesNotRenderFieldAttributes(&case());
}

#[test]
fn testLabelWithCustomAttributesPassedDirectly() {
    abstract_layout_test_case::testLabelWithCustomAttributesPassedDirectly(&case());
}

#[test]
fn testLabelWithCustomTextAndCustomAttributesPassedDirectly() {
    abstract_layout_test_case::testLabelWithCustomTextAndCustomAttributesPassedDirectly(&case());
}

#[test]
fn testLabelWithCustomTextAsOptionAndCustomAttributesPassedDirectly() {
    abstract_layout_test_case::testLabelWithCustomTextAsOptionAndCustomAttributesPassedDirectly(
        &case(),
    );
}

#[test]
fn testLabelFormatName() {
    abstract_layout_test_case::testLabelFormatName(&case());
}

#[test]
fn testLabelFormatId() {
    abstract_layout_test_case::testLabelFormatId(&case());
}

#[test]
fn testLabelFormatAsFormOption() {
    abstract_layout_test_case::testLabelFormatAsFormOption(&case());
}

#[test]
fn testLabelFormatOverriddenOption() {
    abstract_layout_test_case::testLabelFormatOverriddenOption(&case());
}

#[test]
fn testLabelWithoutTranslationOnButton() {
    abstract_layout_test_case::testLabelWithoutTranslationOnButton(&case());
}

#[test]
fn testLabelFormatOnButton() {
    abstract_layout_test_case::testLabelFormatOnButton(&case());
}

#[test]
fn testLabelFormatOnButtonId() {
    abstract_layout_test_case::testLabelFormatOnButtonId(&case());
}

#[test]
fn testHelp() {
    abstract_layout_test_case::testHelp(&case());
}

#[test]
fn testHelpNotSet() {
    abstract_layout_test_case::testHelpNotSet(&case());
}

#[test]
fn testHelpSetLinkFromWidget() {
    abstract_layout_test_case::testHelpSetLinkFromWidget(&case());
}

#[test]
fn testHelpNotSetNotLinkedFromWidget() {
    abstract_layout_test_case::testHelpNotSetNotLinkedFromWidget(&case());
}

#[test]
fn testErrors() {
    abstract_layout_test_case::testErrors(&case());
}

#[test]
fn testOverrideWidgetBlock() {
    abstract_layout_test_case::testOverrideWidgetBlock(&case());
}

#[test]
fn testCheckedCheckbox() {
    abstract_layout_test_case::testCheckedCheckbox(&case());
}

#[test]
fn testUncheckedCheckbox() {
    abstract_layout_test_case::testUncheckedCheckbox(&case());
}

#[test]
fn testCheckboxWithValue() {
    abstract_layout_test_case::testCheckboxWithValue(&case());
}

#[test]
fn testSingleChoice() {
    abstract_layout_test_case::testSingleChoice(&case());
}

#[test]
fn testSelectWithSizeBiggerThanOneCanBeRequired() {
    abstract_layout_test_case::testSelectWithSizeBiggerThanOneCanBeRequired(&case());
}

#[test]
fn testSingleChoiceWithoutTranslation() {
    abstract_layout_test_case::testSingleChoiceWithoutTranslation(&case());
}

#[test]
fn testSingleChoiceWithPlaceholderWithoutTranslation() {
    abstract_layout_test_case::testSingleChoiceWithPlaceholderWithoutTranslation(&case());
}

#[test]
fn testSingleChoiceAttributes() {
    abstract_layout_test_case::testSingleChoiceAttributes(&case());
}

#[test]
fn testSingleChoiceAttributesWithMainAttributes() {
    abstract_layout_test_case::testSingleChoiceAttributesWithMainAttributes(&case());
}

#[test]
fn testSingleExpandedChoiceAttributesWithMainAttributes() {
    abstract_layout_test_case::testSingleExpandedChoiceAttributesWithMainAttributes(&case());
}

#[test]
fn testSingleChoiceWithPreferred() {
    abstract_layout_test_case::testSingleChoiceWithPreferred(&case());
}

#[test]
fn testSingleChoiceWithPreferredAndNoSeparator() {
    abstract_layout_test_case::testSingleChoiceWithPreferredAndNoSeparator(&case());
}

#[test]
fn testSingleChoiceWithPreferredAndBlankSeparator() {
    abstract_layout_test_case::testSingleChoiceWithPreferredAndBlankSeparator(&case());
}

#[test]
fn testChoiceWithOnlyPreferred() {
    abstract_layout_test_case::testChoiceWithOnlyPreferred(&case());
}

#[test]
fn testSingleChoiceNonRequired() {
    abstract_layout_test_case::testSingleChoiceNonRequired(&case());
}

#[test]
fn testSingleChoiceNonRequiredNoneSelected() {
    abstract_layout_test_case::testSingleChoiceNonRequiredNoneSelected(&case());
}

#[test]
fn testSingleChoiceNonRequiredWithPlaceholder() {
    abstract_layout_test_case::testSingleChoiceNonRequiredWithPlaceholder(&case());
}

#[test]
fn testSingleChoiceRequiredWithPlaceholderViaView() {
    abstract_layout_test_case::testSingleChoiceRequiredWithPlaceholderViaView(&case());
}

#[test]
fn testSingleChoiceGrouped() {
    abstract_layout_test_case::testSingleChoiceGrouped(&case());
}

#[test]
fn testMultipleChoice() {
    abstract_layout_test_case::testMultipleChoice(&case());
}

#[test]
fn testMultipleChoiceAttributes() {
    abstract_layout_test_case::testMultipleChoiceAttributes(&case());
}

#[test]
fn testMultipleChoiceSkipsPlaceholder() {
    abstract_layout_test_case::testMultipleChoiceSkipsPlaceholder(&case());
}

#[test]
fn testMultipleChoiceNonRequired() {
    abstract_layout_test_case::testMultipleChoiceNonRequired(&case());
}

#[test]
fn testSingleChoiceExpanded() {
    abstract_layout_test_case::testSingleChoiceExpanded(&case());
}

#[test]
fn testSingleChoiceExpandedWithoutTranslation() {
    abstract_layout_test_case::testSingleChoiceExpandedWithoutTranslation(&case());
}

#[test]
fn testSingleChoiceExpandedAttributes() {
    abstract_layout_test_case::testSingleChoiceExpandedAttributes(&case());
}

#[test]
fn testSingleChoiceExpandedWithPlaceholder() {
    abstract_layout_test_case::testSingleChoiceExpandedWithPlaceholder(&case());
}

#[test]
fn testSingleChoiceExpandedWithPlaceholderWithoutTranslation() {
    abstract_layout_test_case::testSingleChoiceExpandedWithPlaceholderWithoutTranslation(&case());
}

#[test]
fn testSingleChoiceExpandedWithBooleanValue() {
    abstract_layout_test_case::testSingleChoiceExpandedWithBooleanValue(&case());
}

#[test]
fn testMultipleChoiceExpanded() {
    abstract_layout_test_case::testMultipleChoiceExpanded(&case());
}

#[test]
fn testMultipleChoiceExpandedWithoutTranslation() {
    abstract_layout_test_case::testMultipleChoiceExpandedWithoutTranslation(&case());
}

#[test]
fn testMultipleChoiceExpandedAttributes() {
    abstract_layout_test_case::testMultipleChoiceExpandedAttributes(&case());
}

#[test]
fn testCountry() {
    abstract_layout_test_case::testCountry(&case());
}

#[test]
fn testCountryWithPlaceholder() {
    abstract_layout_test_case::testCountryWithPlaceholder(&case());
}

#[test]
fn testEmail() {
    abstract_layout_test_case::testEmail(&case());
}

#[test]
fn testEmailWithMaxLength() {
    abstract_layout_test_case::testEmailWithMaxLength(&case());
}

#[test]
fn testFile() {
    abstract_layout_test_case::testFile(&case());
}

#[test]
fn testHidden() {
    abstract_layout_test_case::testHidden(&case());
}

#[test]
fn testDisabled() {
    abstract_layout_test_case::testDisabled(&case());
}

#[test]
fn testLanguage() {
    abstract_layout_test_case::testLanguage(&case());
}

#[test]
fn testLocale() {
    abstract_layout_test_case::testLocale(&case());
}

#[test]
fn testPassword() {
    abstract_layout_test_case::testPassword(&case());
}

#[test]
fn testPasswordSubmittedWithNotAlwaysEmpty() {
    abstract_layout_test_case::testPasswordSubmittedWithNotAlwaysEmpty(&case());
}

#[test]
fn testPasswordWithMaxLength() {
    abstract_layout_test_case::testPasswordWithMaxLength(&case());
}

#[test]
fn testCheckedRadio() {
    abstract_layout_test_case::testCheckedRadio(&case());
}

#[test]
fn testUncheckedRadio() {
    abstract_layout_test_case::testUncheckedRadio(&case());
}

#[test]
fn testRadioWithValue() {
    abstract_layout_test_case::testRadioWithValue(&case());
}

#[test]
fn testRange() {
    abstract_layout_test_case::testRange(&case());
}

#[test]
fn testRangeWithMinMaxValues() {
    abstract_layout_test_case::testRangeWithMinMaxValues(&case());
}

#[test]
fn testTextarea() {
    abstract_layout_test_case::testTextarea(&case());
}

#[test]
fn testText() {
    abstract_layout_test_case::testText(&case());
}

#[test]
fn testTextWithMaxLength() {
    abstract_layout_test_case::testTextWithMaxLength(&case());
}

#[test]
fn testSearch() {
    abstract_layout_test_case::testSearch(&case());
}

#[test]
fn testTimezone() {
    abstract_layout_test_case::testTimezone(&case());
}

#[test]
fn testTimezoneWithPlaceholder() {
    abstract_layout_test_case::testTimezoneWithPlaceholder(&case());
}

#[test]
fn testUrlWithDefaultProtocol() {
    abstract_layout_test_case::testUrlWithDefaultProtocol(&case());
}

#[test]
fn testUrlWithoutDefaultProtocol() {
    abstract_layout_test_case::testUrlWithoutDefaultProtocol(&case());
}

#[test]
fn testCollectionPrototype() {
    abstract_layout_test_case::testCollectionPrototype(&case());
}

#[test]
fn testEmptyRootFormName() {
    abstract_layout_test_case::testEmptyRootFormName(&case());
}

#[test]
fn testButtonLabelIsEmpty() {
    abstract_layout_test_case::testButtonLabelIsEmpty(&case());
}

#[test]
fn testStartTag() {
    abstract_layout_test_case::testStartTag(&case());
}

#[test]
fn testStartTagForPutRequest() {
    abstract_layout_test_case::testStartTagForPutRequest(&case());
}

#[test]
fn testStartTagWithOverriddenVars() {
    abstract_layout_test_case::testStartTagWithOverriddenVars(&case());
}

#[test]
fn testStartTagForMultipartForm() {
    abstract_layout_test_case::testStartTagForMultipartForm(&case());
}

#[test]
fn testStartTagWithExtraAttributes() {
    abstract_layout_test_case::testStartTagWithExtraAttributes(&case());
}

#[test]
fn testWidgetAttributes() {
    abstract_layout_test_case::testWidgetAttributes(&case());
}

#[test]
fn testWidgetAttributeNameRepeatedIfTrue() {
    abstract_layout_test_case::testWidgetAttributeNameRepeatedIfTrue(&case());
}

#[test]
fn testWidgetAttributeHiddenIfFalse() {
    abstract_layout_test_case::testWidgetAttributeHiddenIfFalse(&case());
}

#[test]
fn testButtonAttributeHiddenIfFalse() {
    abstract_layout_test_case::testButtonAttributeHiddenIfFalse(&case());
}

#[test]
fn testTextareaWithWhitespaceOnlyContentRetainsValue() {
    abstract_layout_test_case::testTextareaWithWhitespaceOnlyContentRetainsValue(&case());
}

#[test]
fn testTextareaWithWhitespaceOnlyContentRetainsValueWhenRenderingForm() {
    abstract_layout_test_case::testTextareaWithWhitespaceOnlyContentRetainsValueWhenRenderingForm(
        &case(),
    );
}

#[test]
fn testWidgetContainerAttributeHiddenIfFalse() {
    abstract_layout_test_case::testWidgetContainerAttributeHiddenIfFalse(&case());
}

#[test]
fn testTranslatedAttributes() {
    abstract_layout_test_case::testTranslatedAttributes(&case());
}

#[test]
fn testAttributesNotTranslatedWhenTranslationDomainIsFalse() {
    abstract_layout_test_case::testAttributesNotTranslatedWhenTranslationDomainIsFalse(&case());
}

#[test]
fn testTel() {
    abstract_layout_test_case::testTel(&case());
}

#[test]
fn testColor() {
    abstract_layout_test_case::testColor(&case());
}

#[test]
fn testLabelWithTranslationParameters() {
    abstract_layout_test_case::testLabelWithTranslationParameters(&case());
}

#[test]
fn testHelpWithTranslationParameters() {
    abstract_layout_test_case::testHelpWithTranslationParameters(&case());
}

#[test]
fn testAttributesWithTranslationParameters() {
    abstract_layout_test_case::testAttributesWithTranslationParameters(&case());
}

#[test]
fn testButtonWithTranslationParameters() {
    abstract_layout_test_case::testButtonWithTranslationParameters(&case());
}

#[test]
fn testSingleChoiceRequiredWithPlaceholder() {
    abstract_layout_test_case::testSingleChoiceRequiredWithPlaceholder(&case());
}

#[test]
fn testLabelWithTranslatableMessage() {
    abstract_layout_test_case::testLabelWithTranslatableMessage(&case());
}

#[test]
fn testHelpWithTranslatableMessage() {
    abstract_layout_test_case::testHelpWithTranslatableMessage(&case());
}

#[test]
fn testSubmitFormNoValidate() {
    abstract_layout_test_case::testSubmitFormNoValidate(&case());
}

#[test]
fn testBirthDay() {
    abstract_layout_test_case::testBirthDay(&case());
}

#[test]
fn testBirthDayWithPlaceholder() {
    abstract_layout_test_case::testBirthDayWithPlaceholder(&case());
}

#[test]
fn testDateChoice() {
    abstract_layout_test_case::testDateChoice(&case());
}

#[test]
fn testDateChoiceWithPlaceholderGlobal() {
    abstract_layout_test_case::testDateChoiceWithPlaceholderGlobal(&case());
}

#[test]
fn testDateChoiceWithPlaceholderOnYear() {
    abstract_layout_test_case::testDateChoiceWithPlaceholderOnYear(&case());
}

#[test]
fn testDateErrorBubbling() {
    abstract_layout_test_case::testDateErrorBubbling(&case());
}

#[test]
fn testDateSingleText() {
    abstract_layout_test_case::testDateSingleText(&case());
}

#[test]
fn testDateText() {
    abstract_layout_test_case::testDateText(&case());
}

#[test]
fn testDateTime() {
    abstract_layout_test_case::testDateTime(&case());
}

#[test]
fn testDateTimeSingleText() {
    abstract_layout_test_case::testDateTimeSingleText(&case());
}

#[test]
fn testDateTimeWithHourAndMinute() {
    abstract_layout_test_case::testDateTimeWithHourAndMinute(&case());
}

#[test]
fn testDateTimeWithPlaceholderGlobal() {
    abstract_layout_test_case::testDateTimeWithPlaceholderGlobal(&case());
}

#[test]
fn testDateTimeWithSeconds() {
    abstract_layout_test_case::testDateTimeWithSeconds(&case());
}

#[test]
fn testDateTimeWithWidgetSingleText() {
    abstract_layout_test_case::testDateTimeWithWidgetSingleText(&case());
}

#[test]
fn testHelpWithTranslatableInterface() {
    abstract_layout_test_case::testHelpWithTranslatableInterface(&case());
}

#[test]
fn testInteger() {
    abstract_layout_test_case::testInteger(&case());
}

#[test]
fn testIntegerTypeWithGroupingRendersAsTextInput() {
    abstract_layout_test_case::testIntegerTypeWithGroupingRendersAsTextInput(&case());
}

#[test]
fn testLabelOnForm() {
    abstract_layout_test_case::testLabelOnForm(&case());
}

#[test]
fn testMoney() {
    let c = &case();
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\MoneyType",
            Value::from(1234.56_f64),
            php_array!["currency" => "EUR"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"input-group\"]\n    [\n        ./span\n            [@class=\"input-group-label\"]\n            [contains(.., \"€\")]\n        /following-sibling::input\n            [@id=\"my&id\"]\n            [@type=\"text\"]\n            [@name=\"name\"]\n            [@class=\"my&class input-group-field\"]\n            [@value=\"1234.56\"]\n    ]\n").unwrap();
}

#[test]
fn testMoneyWithoutPattern() {
    let c = &case();
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\MoneyType",
            Value::from(1234.56_f64),
            php_array!["currency" => false],
        )
        .unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@value=\"1234.56\"]\n",
    )
    .unwrap();
}

#[test]
fn testNumber() {
    abstract_layout_test_case::testNumber(&case());
}

#[test]
fn testPercent() {
    let c = &case();
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\PercentType",
            Value::from(0.1_f64),
            php_array!["rounding_mode" => i64::from(NumberFormatter::ROUND_CEILING)],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"input-group\"]\n    [\n        ./input\n            [@id=\"my&id\"]\n            [@type=\"text\"]\n            [@name=\"name\"]\n            [@class=\"my&class input-group-field\"]\n            [@value=\"10\"]\n        /following-sibling::span\n            [@class=\"input-group-label\"]\n            [contains(.., \"%\")]\n    ]\n").unwrap();
}

#[test]
fn testPercentCustomSymbol() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\PercentType", Value::from(0.1_f64), php_array!["symbol" => "‱", "rounding_mode" => i64::from(NumberFormatter::ROUND_CEILING)]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"input-group\"]\n    [\n        ./input\n            [@id=\"my&id\"]\n            [@type=\"text\"]\n            [@name=\"name\"]\n            [@class=\"my&class input-group-field\"]\n            [@value=\"10\"]\n        /following-sibling::span\n            [@class=\"input-group-label\"]\n            [contains(.., \"‱\")]\n    ]\n").unwrap();
}

#[test]
fn testPercentNoSymbol() {
    abstract_layout_test_case::testPercentNoSymbol(&case());
}

#[test]
fn testRenderNumberWithHtml5NumberType() {
    abstract_layout_test_case::testRenderNumberWithHtml5NumberType(&case());
}

#[test]
fn testRenderNumberWithHtml5NumberTypeAndStepAttribute() {
    abstract_layout_test_case::testRenderNumberWithHtml5NumberTypeAndStepAttribute(&case());
}

#[test]
fn testTime() {
    abstract_layout_test_case::testTime(&case());
}

#[test]
fn testTimeErrorBubbling() {
    abstract_layout_test_case::testTimeErrorBubbling(&case());
}

#[test]
fn testTimeSingleText() {
    abstract_layout_test_case::testTimeSingleText(&case());
}

#[test]
fn testTimeText() {
    abstract_layout_test_case::testTimeText(&case());
}

#[test]
fn testTimeWithPlaceholderGlobal() {
    abstract_layout_test_case::testTimeWithPlaceholderGlobal(&case());
}

#[test]
fn testTimeWithPlaceholderOnYear() {
    abstract_layout_test_case::testTimeWithPlaceholderOnYear(&case());
}

#[test]
fn testTimeWithSeconds() {
    abstract_layout_test_case::testTimeWithSeconds(&case());
}

#[test]
fn testWeekChoices() {
    abstract_layout_test_case::testWeekChoices(&case());
}

#[test]
fn testWeekSingleText() {
    abstract_layout_test_case::testWeekSingleText(&case());
}

#[test]
fn testWeekSingleTextNoHtml5() {
    abstract_layout_test_case::testWeekSingleTextNoHtml5(&case());
}

#[test]
fn testWeekText() {
    abstract_layout_test_case::testWeekText(&case());
}

#[test]
fn testBoundsRow() {
    abstract_layout_test_case::testBoundsRow(&case());
}

#[test]
fn testBoundsRowWithoutLabel() {
    abstract_layout_test_case::testBoundsRowWithoutLabel(&case());
}

#[test]
fn testSingleChoiceGroupedWithTranslatableGroupLabels() {
    abstract_layout_test_case::testSingleChoiceGroupedWithTranslatableGroupLabels(&case());
}

#[test]
fn testPolymorphicCollectionPrototypes() {
    abstract_layout_test_case::testPolymorphicCollectionPrototypes(&case());
}

#[test]
fn testStartTagRendersNoIdWhenNothingReferencesIt() {
    abstract_layout_test_case::testStartTagRendersNoIdWhenNothingReferencesIt(&case());
}

#[test]
fn testStartTagIdIsWhatFormAttrChildrenReference() {
    abstract_layout_test_case::testStartTagIdIsWhatFormAttrChildrenReference(&case());
}

#[test]
fn testStartTagIdIsTheFormAttrStringIdentifier() {
    abstract_layout_test_case::testStartTagIdIsTheFormAttrStringIdentifier(&case());
}

#[test]
fn testStartTagKeepsAnExplicitIdFromAttr() {
    abstract_layout_test_case::testStartTagKeepsAnExplicitIdFromAttr(&case());
}

#[test]
fn testStartTagRendersTheFormNameByDefault() {
    abstract_layout_test_case::testStartTagRendersTheFormNameByDefault(&case());
}

#[test]
fn testStartTagWithNameDisabledFromAttr() {
    abstract_layout_test_case::testStartTagWithNameDisabledFromAttr(&case());
}

#[test]
fn testStartTagWithNameOverriddenFromAttr() {
    abstract_layout_test_case::testStartTagWithNameOverriddenFromAttr(&case());
}

#[test]
fn testRowWithRowAttr() {
    abstract_div_layout_test_case::testRowWithRowAttr(&case());
}

#[test]
fn testButtonRowWithRowAttr() {
    abstract_div_layout_test_case::testButtonRowWithRowAttr(&case());
}

#[test]
fn testChoiceWithTranslatableLabelAndTranslationParameters() {
    abstract_layout_test_case::testChoiceWithTranslatableLabelAndTranslationParameters(&case());
}

#[test]
fn testExpandedChoiceWithTranslatableLabelAndTranslationParameters() {
    abstract_layout_test_case::testExpandedChoiceWithTranslatableLabelAndTranslationParameters(
        &case(),
    );
}

#[test]
fn testHelpWithTranslatableMessageAndTranslationParameters() {
    abstract_layout_test_case::testHelpWithTranslatableMessageAndTranslationParameters(&case());
}

#[test]
fn testLabelWithTranslatableMessageAndTranslationParameters() {
    abstract_layout_test_case::testLabelWithTranslatableMessageAndTranslationParameters(&case());
}

#[test]
fn testTranslatableAttributesWithInheritedTranslationParameters() {
    abstract_layout_test_case::testTranslatableAttributesWithInheritedTranslationParameters(&case());
}
