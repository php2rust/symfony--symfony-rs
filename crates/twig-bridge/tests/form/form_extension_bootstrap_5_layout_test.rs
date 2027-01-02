//! Port of Tests/Extension/FormExtensionBootstrap5LayoutTest.php: the `bootstrap_5_layout.html.twig` layout (with the
//! `custom_widgets.html.twig` fixture theme), its own tests, and the
//! inherited tests over it.
//!
//! Generated from the PHP tests by a converter.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/FormExtensionBootstrap5LayoutTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};

use super::form_layout_test_case::{CLASS_IS, Case, Layout};
use super::{
    abstract_bootstrap_3_layout_test_case, abstract_bootstrap_4_layout_test_case,
    abstract_bootstrap_5_layout_test_case, abstract_layout_test_case,
};

/// `getTemplatePaths()`, `getThemes()` and `getTwigGlobals()`.
const LAYOUT: Layout = Layout {
    templates: super::layout_templates,
    themes: &["bootstrap_5_layout.html.twig", "custom_widgets.html.twig"],
    globals: || vec![],
    widget_class: CLASS_IS,
};

/// `setUp()`.
fn case() -> Case {
    Case::new(&LAYOUT)
}

#[test]
fn testStartTagHasNoActionAttributeWhenActionIsEmpty() {
    let c = &case();
    let form = c
        .factory
        .create(
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            php_array!["method" => "get", "action" => ""],
        )
        .unwrap();
    let html = c
        .render_start(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    assert_eq!("<form name=\"form\" method=\"get\">", html);
}

#[test]
fn testStartTagHasActionAttributeWhenActionIsZero() {
    let c = &case();
    let form = c
        .factory
        .create(
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            php_array!["method" => "get", "action" => "0"],
        )
        .unwrap();
    let html = c
        .render_start(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    assert_eq!("<form name=\"form\" method=\"get\" action=\"0\">", html);
}

// The inherited tests.

#[test]
fn testRow() {
    abstract_bootstrap_5_layout_test_case::testRow(&case());
}

#[test]
fn testRowWithCustomClass() {
    abstract_bootstrap_5_layout_test_case::testRowWithCustomClass(&case());
}

#[test]
fn testLabelDoesNotRenderFieldAttributes() {
    abstract_bootstrap_5_layout_test_case::testLabelDoesNotRenderFieldAttributes(&case());
}

#[test]
fn testLabelWithCustomAttributesPassedDirectly() {
    abstract_bootstrap_5_layout_test_case::testLabelWithCustomAttributesPassedDirectly(&case());
}

#[test]
fn testLabelWithCustomTextAndCustomAttributesPassedDirectly() {
    abstract_bootstrap_5_layout_test_case::testLabelWithCustomTextAndCustomAttributesPassedDirectly(
        &case(),
    );
}

#[test]
fn testLabelWithCustomTextAsOptionAndCustomAttributesPassedDirectly() {
    abstract_bootstrap_5_layout_test_case::testLabelWithCustomTextAsOptionAndCustomAttributesPassedDirectly(&case());
}

#[test]
fn testLabelHtmlDefaultIsFalse() {
    abstract_bootstrap_5_layout_test_case::testLabelHtmlDefaultIsFalse(&case());
}

#[test]
fn testLabelHtmlIsTrue() {
    abstract_bootstrap_5_layout_test_case::testLabelHtmlIsTrue(&case());
}

#[test]
fn testHelp() {
    abstract_bootstrap_5_layout_test_case::testHelp(&case());
}

#[test]
fn testHelpAttr() {
    abstract_bootstrap_5_layout_test_case::testHelpAttr(&case());
}

#[test]
fn testHelpHtmlDefaultIsFalse() {
    abstract_bootstrap_5_layout_test_case::testHelpHtmlDefaultIsFalse(&case());
}

#[test]
fn testHelpHtmlIsFalse() {
    abstract_bootstrap_5_layout_test_case::testHelpHtmlIsFalse(&case());
}

#[test]
fn testHelpHtmlIsTrue() {
    abstract_bootstrap_5_layout_test_case::testHelpHtmlIsTrue(&case());
}

#[test]
fn testRootErrors() {
    abstract_bootstrap_5_layout_test_case::testRootErrors(&case());
}

#[test]
fn testRowErrors() {
    abstract_bootstrap_5_layout_test_case::testRowErrors(&case());
}

#[test]
fn testSingleChoiceAttributesWithMainAttributes() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceAttributesWithMainAttributes(&case());
}

#[test]
fn testCheckboxRowWithHelp() {
    abstract_bootstrap_5_layout_test_case::testCheckboxRowWithHelp(&case());
}

#[test]
fn testCheckboxSwitchWithValue() {
    abstract_bootstrap_5_layout_test_case::testCheckboxSwitchWithValue(&case());
}

#[test]
fn testCheckboxToggleWithValue() {
    abstract_bootstrap_5_layout_test_case::testCheckboxToggleWithValue(&case());
}

#[test]
fn testMultipleChoiceSkipsPlaceholder() {
    abstract_bootstrap_5_layout_test_case::testMultipleChoiceSkipsPlaceholder(&case());
}

#[test]
fn testSingleChoice() {
    abstract_bootstrap_5_layout_test_case::testSingleChoice(&case());
}

#[test]
fn testSingleChoiceWithoutTranslation() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceWithoutTranslation(&case());
}

#[test]
fn testSingleChoiceWithPlaceholderWithoutTranslation() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceWithPlaceholderWithoutTranslation(
        &case(),
    );
}

#[test]
fn testSingleChoiceAttributes() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceAttributes(&case());
}

#[test]
fn testSingleChoiceWithPreferred() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceWithPreferred(&case());
}

#[test]
fn testSingleChoiceWithPreferredIsNotDuplicated() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceWithPreferredIsNotDuplicated(&case());
}

#[test]
fn testSingleChoiceWithSelectedPreferred() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceWithSelectedPreferred(&case());
}

#[test]
fn testSingleChoiceWithPreferredAndNoSeparator() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceWithPreferredAndNoSeparator(&case());
}

#[test]
fn testSingleChoiceWithPreferredAndBlankSeparator() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceWithPreferredAndBlankSeparator(&case());
}

#[test]
fn testChoiceWithOnlyPreferred() {
    abstract_bootstrap_5_layout_test_case::testChoiceWithOnlyPreferred(&case());
}

#[test]
fn testSingleChoiceNonRequired() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceNonRequired(&case());
}

#[test]
fn testSingleChoiceNonRequiredNoneSelected() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceNonRequiredNoneSelected(&case());
}

#[test]
fn testSingleChoiceNonRequiredWithPlaceholder() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceNonRequiredWithPlaceholder(&case());
}

#[test]
fn testSingleChoiceRequiredWithPlaceholderViaView() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceRequiredWithPlaceholderViaView(&case());
}

#[test]
fn testSingleChoiceGrouped() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceGrouped(&case());
}

#[test]
fn testMultipleChoice() {
    abstract_bootstrap_5_layout_test_case::testMultipleChoice(&case());
}

#[test]
fn testMultipleChoiceAttributes() {
    abstract_bootstrap_5_layout_test_case::testMultipleChoiceAttributes(&case());
}

#[test]
fn testMultipleChoiceNonRequired() {
    abstract_bootstrap_5_layout_test_case::testMultipleChoiceNonRequired(&case());
}

#[test]
fn testRadioRowWithHelp() {
    abstract_bootstrap_5_layout_test_case::testRadioRowWithHelp(&case());
}

#[test]
fn testFile() {
    abstract_bootstrap_5_layout_test_case::testFile(&case());
}

#[test]
fn testFileWithGroup() {
    abstract_bootstrap_5_layout_test_case::testFileWithGroup(&case());
}

#[test]
fn testCountry() {
    abstract_bootstrap_5_layout_test_case::testCountry(&case());
}

#[test]
fn testCountryWithPlaceholder() {
    abstract_bootstrap_5_layout_test_case::testCountryWithPlaceholder(&case());
}

#[test]
fn testLanguage() {
    abstract_bootstrap_5_layout_test_case::testLanguage(&case());
}

#[test]
fn testLocale() {
    abstract_bootstrap_5_layout_test_case::testLocale(&case());
}

#[test]
fn testRange() {
    abstract_bootstrap_5_layout_test_case::testRange(&case());
}

#[test]
fn testRangeWithMinMaxValues() {
    abstract_bootstrap_5_layout_test_case::testRangeWithMinMaxValues(&case());
}

#[test]
fn testColor() {
    abstract_bootstrap_5_layout_test_case::testColor(&case());
}

#[test]
fn testTimezone() {
    abstract_bootstrap_5_layout_test_case::testTimezone(&case());
}

#[test]
fn testTimezoneWithPlaceholder() {
    abstract_bootstrap_5_layout_test_case::testTimezoneWithPlaceholder(&case());
}

#[test]
fn testFloatingLabel() {
    abstract_bootstrap_5_layout_test_case::testFloatingLabel(&case());
}

#[test]
fn testSingleChoiceRequiredWithPlaceholder() {
    abstract_bootstrap_5_layout_test_case::testSingleChoiceRequiredWithPlaceholder(&case());
}

#[test]
fn testLegendOnExpandedType() {
    abstract_bootstrap_4_layout_test_case::testLegendOnExpandedType(&case());
}

#[test]
fn testCheckedCheckbox() {
    abstract_bootstrap_4_layout_test_case::testCheckedCheckbox(&case());
}

#[test]
fn testSingleExpandedChoiceAttributesWithMainAttributes() {
    abstract_bootstrap_4_layout_test_case::testSingleExpandedChoiceAttributesWithMainAttributes(
        &case(),
    );
}

#[test]
fn testUncheckedCheckbox() {
    abstract_bootstrap_4_layout_test_case::testUncheckedCheckbox(&case());
}

#[test]
fn testCheckboxWithValue() {
    abstract_bootstrap_4_layout_test_case::testCheckboxWithValue(&case());
}

#[test]
fn testSingleChoiceExpanded() {
    abstract_bootstrap_4_layout_test_case::testSingleChoiceExpanded(&case());
}

#[test]
fn testSingleChoiceExpandedWithLabelsAsFalse() {
    abstract_bootstrap_4_layout_test_case::testSingleChoiceExpandedWithLabelsAsFalse(&case());
}

#[test]
fn testSingleChoiceExpandedWithLabelsSetByCallable() {
    abstract_bootstrap_4_layout_test_case::testSingleChoiceExpandedWithLabelsSetByCallable(&case());
}

#[test]
fn testSingleChoiceExpandedWithLabelsSetFalseByCallable() {
    abstract_bootstrap_4_layout_test_case::testSingleChoiceExpandedWithLabelsSetFalseByCallable(
        &case(),
    );
}

#[test]
fn testSingleChoiceExpandedWithoutTranslation() {
    abstract_bootstrap_4_layout_test_case::testSingleChoiceExpandedWithoutTranslation(&case());
}

#[test]
fn testSingleChoiceExpandedAttributes() {
    abstract_bootstrap_4_layout_test_case::testSingleChoiceExpandedAttributes(&case());
}

#[test]
fn testSingleChoiceExpandedWithPlaceholder() {
    abstract_bootstrap_4_layout_test_case::testSingleChoiceExpandedWithPlaceholder(&case());
}

#[test]
fn testSingleChoiceExpandedWithPlaceholderWithoutTranslation() {
    abstract_bootstrap_4_layout_test_case::testSingleChoiceExpandedWithPlaceholderWithoutTranslation(&case());
}

#[test]
fn testSingleChoiceExpandedWithBooleanValue() {
    abstract_bootstrap_4_layout_test_case::testSingleChoiceExpandedWithBooleanValue(&case());
}

#[test]
fn testMultipleChoiceExpanded() {
    abstract_bootstrap_4_layout_test_case::testMultipleChoiceExpanded(&case());
}

#[test]
fn testMultipleChoiceExpandedWithLabelsAsFalse() {
    abstract_bootstrap_4_layout_test_case::testMultipleChoiceExpandedWithLabelsAsFalse(&case());
}

#[test]
fn testMultipleChoiceExpandedWithLabelsSetByCallable() {
    abstract_bootstrap_4_layout_test_case::testMultipleChoiceExpandedWithLabelsSetByCallable(
        &case(),
    );
}

#[test]
fn testMultipleChoiceExpandedWithLabelsSetFalseByCallable() {
    abstract_bootstrap_4_layout_test_case::testMultipleChoiceExpandedWithLabelsSetFalseByCallable(
        &case(),
    );
}

#[test]
fn testMultipleChoiceExpandedWithoutTranslation() {
    abstract_bootstrap_4_layout_test_case::testMultipleChoiceExpandedWithoutTranslation(&case());
}

#[test]
fn testMultipleChoiceExpandedAttributes() {
    abstract_bootstrap_4_layout_test_case::testMultipleChoiceExpandedAttributes(&case());
}

#[test]
fn testCheckedRadio() {
    abstract_bootstrap_4_layout_test_case::testCheckedRadio(&case());
}

#[test]
fn testUncheckedRadio() {
    abstract_bootstrap_4_layout_test_case::testUncheckedRadio(&case());
}

#[test]
fn testRadioWithValue() {
    abstract_bootstrap_4_layout_test_case::testRadioWithValue(&case());
}

#[test]
fn testButtonAttributeNameRepeatedIfTrue() {
    abstract_bootstrap_4_layout_test_case::testButtonAttributeNameRepeatedIfTrue(&case());
}

#[test]
fn testOverrideWidgetBlock() {
    abstract_bootstrap_3_layout_test_case::testOverrideWidgetBlock(&case());
}

#[test]
fn testSelectWithSizeBiggerThanOneCanBeRequired() {
    abstract_bootstrap_3_layout_test_case::testSelectWithSizeBiggerThanOneCanBeRequired(&case());
}

#[test]
fn testEmail() {
    abstract_bootstrap_3_layout_test_case::testEmail(&case());
}

#[test]
fn testEmailWithMaxLength() {
    abstract_bootstrap_3_layout_test_case::testEmailWithMaxLength(&case());
}

#[test]
fn testHidden() {
    abstract_bootstrap_3_layout_test_case::testHidden(&case());
}

#[test]
fn testDisabled() {
    abstract_bootstrap_3_layout_test_case::testDisabled(&case());
}

#[test]
fn testPassword() {
    abstract_bootstrap_3_layout_test_case::testPassword(&case());
}

#[test]
fn testPasswordSubmittedWithNotAlwaysEmpty() {
    abstract_bootstrap_3_layout_test_case::testPasswordSubmittedWithNotAlwaysEmpty(&case());
}

#[test]
fn testPasswordWithMaxLength() {
    abstract_bootstrap_3_layout_test_case::testPasswordWithMaxLength(&case());
}

#[test]
fn testTextarea() {
    abstract_bootstrap_3_layout_test_case::testTextarea(&case());
}

#[test]
fn testText() {
    abstract_bootstrap_3_layout_test_case::testText(&case());
}

#[test]
fn testTextWithMaxLength() {
    abstract_bootstrap_3_layout_test_case::testTextWithMaxLength(&case());
}

#[test]
fn testSearch() {
    abstract_bootstrap_3_layout_test_case::testSearch(&case());
}

#[test]
fn testUrlWithDefaultProtocol() {
    abstract_bootstrap_3_layout_test_case::testUrlWithDefaultProtocol(&case());
}

#[test]
fn testUrlWithoutDefaultProtocol() {
    abstract_bootstrap_3_layout_test_case::testUrlWithoutDefaultProtocol(&case());
}

#[test]
fn testButton() {
    abstract_bootstrap_3_layout_test_case::testButton(&case());
}

#[test]
fn testButtonlabelWithoutTranslation() {
    abstract_bootstrap_3_layout_test_case::testButtonlabelWithoutTranslation(&case());
}

#[test]
fn testButtonLabelHtmlDefaultIsFalse() {
    abstract_bootstrap_3_layout_test_case::testButtonLabelHtmlDefaultIsFalse(&case());
}

#[test]
fn testButtonLabelHtmlIsTrue() {
    abstract_bootstrap_3_layout_test_case::testButtonLabelHtmlIsTrue(&case());
}

#[test]
fn testSubmit() {
    abstract_bootstrap_3_layout_test_case::testSubmit(&case());
}

#[test]
fn testReset() {
    abstract_bootstrap_3_layout_test_case::testReset(&case());
}

#[test]
fn testWidgetAttributes() {
    abstract_bootstrap_3_layout_test_case::testWidgetAttributes(&case());
}

#[test]
fn testWidgetAttributeNameRepeatedIfTrue() {
    abstract_bootstrap_3_layout_test_case::testWidgetAttributeNameRepeatedIfTrue(&case());
}

#[test]
fn testButtonAttributes() {
    abstract_bootstrap_3_layout_test_case::testButtonAttributes(&case());
}

#[test]
fn testTel() {
    abstract_bootstrap_3_layout_test_case::testTel(&case());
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
    abstract_bootstrap_5_layout_test_case::testBirthDay(&case());
}

#[test]
fn testBirthDayWithPlaceholder() {
    abstract_bootstrap_5_layout_test_case::testBirthDayWithPlaceholder(&case());
}

#[test]
fn testDateChoice() {
    abstract_bootstrap_5_layout_test_case::testDateChoice(&case());
}

#[test]
fn testDateChoiceWithPlaceholderGlobal() {
    abstract_bootstrap_5_layout_test_case::testDateChoiceWithPlaceholderGlobal(&case());
}

#[test]
fn testDateChoiceWithPlaceholderOnYear() {
    abstract_bootstrap_5_layout_test_case::testDateChoiceWithPlaceholderOnYear(&case());
}

#[test]
fn testDateErrorBubbling() {
    abstract_layout_test_case::testDateErrorBubbling(&case());
}

#[test]
fn testDateIntervalWithError() {
    abstract_bootstrap_5_layout_test_case::testDateIntervalWithError(&case());
}

#[test]
fn testDateSingleText() {
    abstract_bootstrap_3_layout_test_case::testDateSingleText(&case());
}

#[test]
fn testDateText() {
    abstract_bootstrap_5_layout_test_case::testDateText(&case());
}

#[test]
fn testDateTime() {
    abstract_bootstrap_5_layout_test_case::testDateTime(&case());
}

#[test]
fn testDateTimeSingleText() {
    abstract_bootstrap_5_layout_test_case::testDateTimeSingleText(&case());
}

#[test]
fn testDateTimeWithError() {
    abstract_bootstrap_5_layout_test_case::testDateTimeWithError(&case());
}

#[test]
fn testDateTimeWithHourAndMinute() {
    abstract_bootstrap_5_layout_test_case::testDateTimeWithHourAndMinute(&case());
}

#[test]
fn testDateTimeWithPlaceholderGlobal() {
    abstract_bootstrap_5_layout_test_case::testDateTimeWithPlaceholderGlobal(&case());
}

#[test]
fn testDateTimeWithSeconds() {
    abstract_bootstrap_5_layout_test_case::testDateTimeWithSeconds(&case());
}

#[test]
fn testDateTimeWithWidgetSingleText() {
    abstract_bootstrap_3_layout_test_case::testDateTimeWithWidgetSingleText(&case());
}

#[test]
fn testDateWithError() {
    abstract_bootstrap_5_layout_test_case::testDateWithError(&case());
}

#[test]
fn testHelpWithTranslatableInterface() {
    abstract_layout_test_case::testHelpWithTranslatableInterface(&case());
}

#[test]
fn testInteger() {
    abstract_bootstrap_3_layout_test_case::testInteger(&case());
}

#[test]
fn testIntegerTypeWithGroupingRendersAsTextInput() {
    abstract_bootstrap_3_layout_test_case::testIntegerTypeWithGroupingRendersAsTextInput(&case());
}

#[test]
fn testLabelOnForm() {
    abstract_bootstrap_4_layout_test_case::testLabelOnForm(&case());
}

#[test]
fn testMoney() {
    abstract_bootstrap_5_layout_test_case::testMoney(&case());
}

#[test]
fn testMoneyWidgetInIso() {
    let c = &Case::with_charset(&LAYOUT, Some(b"ISO-8859-1"));
    let view = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\MoneyType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .create_view(None)
        .unwrap();

    assert_eq!(
        "<div class=\"input-group \"><span class=\"input-group-text\">&euro; </span><input type=\"text\" id=\"name\" name=\"name\" required=\"required\" inputmode=\"decimal\" class=\"form-control\" /></div>",
        c.render_widget(&view, PhpArray::new()).unwrap().trim()
    );
}

#[test]
fn testMoneyWithoutCurrency() {
    abstract_bootstrap_3_layout_test_case::testMoneyWithoutCurrency(&case());
}

#[test]
fn testNumber() {
    abstract_bootstrap_3_layout_test_case::testNumber(&case());
}

#[test]
fn testPercent() {
    abstract_bootstrap_5_layout_test_case::testPercent(&case());
}

#[test]
fn testPercentCustomSymbol() {
    abstract_bootstrap_5_layout_test_case::testPercentCustomSymbol(&case());
}

#[test]
fn testPercentNoSymbol() {
    abstract_bootstrap_4_layout_test_case::testPercentNoSymbol(&case());
}

#[test]
fn testRenderNumberWithHtml5NumberType() {
    abstract_bootstrap_3_layout_test_case::testRenderNumberWithHtml5NumberType(&case());
}

#[test]
fn testRenderNumberWithHtml5NumberTypeAndStepAttribute() {
    abstract_bootstrap_3_layout_test_case::testRenderNumberWithHtml5NumberTypeAndStepAttribute(
        &case(),
    );
}

#[test]
fn testTime() {
    abstract_bootstrap_5_layout_test_case::testTime(&case());
}

#[test]
fn testTimeErrorBubbling() {
    abstract_layout_test_case::testTimeErrorBubbling(&case());
}

#[test]
fn testTimeSingleText() {
    abstract_bootstrap_3_layout_test_case::testTimeSingleText(&case());
}

#[test]
fn testTimeText() {
    abstract_bootstrap_5_layout_test_case::testTimeText(&case());
}

#[test]
fn testTimeWithError() {
    abstract_bootstrap_5_layout_test_case::testTimeWithError(&case());
}

#[test]
fn testTimeWithPlaceholderGlobal() {
    abstract_bootstrap_5_layout_test_case::testTimeWithPlaceholderGlobal(&case());
}

#[test]
fn testTimeWithPlaceholderOnYear() {
    abstract_bootstrap_5_layout_test_case::testTimeWithPlaceholderOnYear(&case());
}

#[test]
fn testTimeWithSeconds() {
    abstract_bootstrap_5_layout_test_case::testTimeWithSeconds(&case());
}

#[test]
fn testWeekChoices() {
    abstract_bootstrap_5_layout_test_case::testWeekChoices(&case());
}

#[test]
fn testWeekSingleText() {
    abstract_bootstrap_3_layout_test_case::testWeekSingleText(&case());
}

#[test]
fn testWeekSingleTextNoHtml5() {
    abstract_bootstrap_3_layout_test_case::testWeekSingleTextNoHtml5(&case());
}

#[test]
fn testWeekText() {
    abstract_bootstrap_3_layout_test_case::testWeekText(&case());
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
fn testCheckboxRowWithErrors() {
    abstract_bootstrap_3_layout_test_case::testCheckboxRowWithErrors(&case());
}

#[test]
fn testChoiceWithTranslatableLabelAndTranslationParameters() {
    abstract_layout_test_case::testChoiceWithTranslatableLabelAndTranslationParameters(&case());
}

#[test]
fn testExpandedChoiceRowWithErrors() {
    abstract_bootstrap_3_layout_test_case::testExpandedChoiceRowWithErrors(&case());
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
fn testRadioRowWithErrors() {
    abstract_bootstrap_3_layout_test_case::testRadioRowWithErrors(&case());
}

#[test]
fn testTranslatableAttributesWithInheritedTranslationParameters() {
    abstract_layout_test_case::testTranslatableAttributesWithInheritedTranslationParameters(&case());
}
