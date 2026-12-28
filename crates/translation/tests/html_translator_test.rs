//! HtmlTranslatorTest.php at symfony/translation v8.2.2. Names and
//! assertions are PHPUnit's; the providers' parameters and tags are written
//! as JSON, where `{"$stringable": 1}` is upstream's object with a
//! `__toString()` method and `{"$message": ..., "$p": ...}` a
//! `TranslatableMessage`.
//!
//! Upstream: symfony/translation Tests/HtmlTranslatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpObject, PhpString, Thrown, Value, php_array,
};
use php2rs_rustfony_translation::data_collector_translator::DataCollectorTranslator;
use php2rs_rustfony_translation::html_translator::HtmlTranslator;
use php2rs_rustfony_translation::loader::ArrayLoader;
use php2rs_rustfony_translation::logging_translator::LoggingTranslator;
use php2rs_rustfony_translation::pseudo_localization_translator::{
    Options, PseudoLocalizationTranslator,
};
use php2rs_rustfony_translation::translatable_message::TranslatableMessage;
use php2rs_rustfony_translation::{INTL_DOMAIN_SUFFIX, IdentityTranslator, Translator};
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_translation_contracts::TranslatorInterface;

const DEFINITION: &str = r#"The "b" tag must be an array with a "tag" key and an optional "attr" key, or a non-empty list of such arrays."#;

/// The provider's object with a `__toString()` method.
#[derive(Debug)]
struct Stringable;

impl PhpObject for Stringable {
    fn class(&self) -> &'static str {
        "Stringable@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from("<i>"))
    }
}

fn message(id: &str, parameters: PhpArray) -> Value {
    Value::Object(Arc::new(TranslatableMessage::new(id, parameters, None)))
}

/// The objects written in the JSON.
fn with_objects(value: Value) -> Value {
    let Value::Array(values) = value else {
        return value;
    };
    if values.get(&Key::from("$stringable")).is_some() {
        return Value::Object(Arc::new(Stringable));
    }
    if let Some(id) = values.get(&Key::from("$message")) {
        let id = id.to_php_string().expect("a string");
        let parameters = match values.get(&Key::from("$p")) {
            Some(Value::Array(parameters)) => parameters.clone(),
            _ => PhpArray::new(),
        };
        return message(&id.to_string_lossy(), parameters);
    }
    Value::Array(
        values
            .iter()
            .map(|(key, value)| (key.clone(), with_objects(value.clone())))
            .collect(),
    )
}

fn array(json: &str) -> PhpArray {
    match php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false) {
        Ok(value) => match with_objects(value) {
            Value::Array(array) => array,
            value => panic!("no array: {value:?}"),
        },
        Err(e) => panic!("{e:?}"),
    }
}

/// `['b' => ['tag' => 'strong']]`.
fn strong() -> PhpArray {
    array(r#"{"b": {"tag": "strong"}}"#)
}

fn identity() -> HtmlTranslator {
    HtmlTranslator::with_translator(Arc::new(IdentityTranslator::new()))
}

/// `$translator->trans($id, $tags, $parameters, null, $locale)`.
fn trans(
    translator: &HtmlTranslator,
    id: &str,
    tags: &PhpArray,
    parameters: &PhpArray,
    locale: Option<&str>,
) -> String {
    translator
        .trans(id.as_bytes(), tags, parameters, None, locale)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[rstest]
#[case::tag(
    "Hello <em>Fabien</em>!",
    "Hello <strong>%name%</strong>!",
    r#"{"%name%": "Fabien"}"#,
    r#"{"strong": {"tag": "em"}}"#
)]
#[case::tag_with_attributes(
    r#"Hello <span class="underline" data-id="42">Fabien</span>!"#,
    "Hello <strong>%name%</strong>!",
    r#"{"%name%": "Fabien"}"#,
    r#"{"strong": {"tag": "span", "attr": {"class": "underline", "data-id": 42}}}"#
)]
#[case::attribute_values_are_escaped(
    r#"<a href="&quot; onclick=&quot;alert(1)&amp;">here</a>"#,
    "<link>here</link>",
    "{}",
    r#"{"link": {"tag": "a", "attr": {"href": "\" onclick=\"alert(1)&"}}}"#
)]
#[case::boolean_and_null_attributes(
    "<button disabled>OK</button>",
    "<b>OK</b>",
    "{}",
    r#"{"b": {"tag": "button", "attr": {"disabled": true, "hidden": false, "title": null}}}"#
)]
#[case::float_and_stringable_attribute_values(
    r#"<span data-price="1.5" title="&lt;i&gt;">OK</span>"#,
    "<b>OK</b>",
    "{}",
    r#"{"b": {"tag": "span", "attr": {"data-price": 1.5, "title": {"$stringable": 1}}}}"#
)]
#[case::list_of_elements_from_the_outermost_to_the_innermost(
    r#"Ships on <span class="underline"><time datetime="2026-05-05">May 5</time></span>"#,
    "Ships on <date>%date%</date>",
    r#"{"%date%": "May 5"}"#,
    r#"{"date": [{"tag": "span", "attr": {"class": "underline"}}, {"tag": "time", "attr": {"datetime": "2026-05-05"}}]}"#
)]
#[case::tag_names_with_underscores_and_hyphens(
    r#"<a href="/login">sign in</a> or <a href="/register">sign up</a>"#,
    "<signin_link>sign in</signin_link> or <sign-up>sign up</sign-up>",
    "{}",
    r#"{"signin_link": {"tag": "a", "attr": {"href": "/login"}}, "sign-up": {"tag": "a", "attr": {"href": "/register"}}}"#
)]
#[case::custom_element(
    "<my-element>OK</my-element>",
    "<b>OK</b>",
    "{}",
    r#"{"b": {"tag": "my-element"}}"#
)]
#[case::escapable_raw_text_element(
    "<textarea>&lt;/textarea&gt;</textarea>",
    "<b>%value%</b>",
    r#"{"%value%": "</textarea>"}"#,
    r#"{"b": {"tag": "textarea"}}"#
)]
#[case::no_tags("Tom &amp; Jerry &lt;3", "Tom & Jerry <3", "{}", "{}")]
#[case::empty_message("", "", "{}", "{}")]
#[case::parameter_with_html_is_escaped(
    "Hello <b>&lt;script&gt;alert(1)&lt;/script&gt;</b>!",
    "Hello <strong>%name%</strong>!",
    r#"{"%name%": "<script>alert(1)</script>"}"#,
    r#"{"strong": {"tag": "b"}}"#
)]
#[case::parameter_with_a_declared_tag_is_escaped(
    "Hello <b>&lt;strong&gt;pwned&lt;/strong&gt;</b>!",
    "Hello <strong>%name%</strong>!",
    r#"{"%name%": "<strong>pwned</strong>"}"#,
    r#"{"strong": {"tag": "b"}}"#
)]
#[case::parameter_with_quotes_and_ampersands_is_escaped(
    "Hello <b>&quot;Tom&quot; &amp; &#039;Jerry&#039;</b>!",
    "Hello <strong>%name%</strong>!",
    r#"{"%name%": "\"Tom\" & 'Jerry'"}"#,
    r#"{"strong": {"tag": "b"}}"#
)]
#[case::parameter_with_an_entity_is_escaped(
    "Hello <b>&amp;lt;b&amp;gt;</b>!",
    "Hello <strong>%name%</strong>!",
    r#"{"%name%": "&lt;b&gt;"}"#,
    r#"{"strong": {"tag": "b"}}"#
)]
#[case::stringable_parameter_is_escaped(
    "Hello <b>&lt;i&gt;</b>!",
    "Hello <strong>%name%</strong>!",
    r#"{"%name%": {"$stringable": 1}}"#,
    r#"{"strong": {"tag": "b"}}"#
)]
#[case::translatable_parameter_is_translated_then_escaped(
    "From &lt;b&gt;&lt;i&gt;&lt;/b&gt;",
    "From %who%",
    r#"{"%who%": {"$message": "<b>%name%</b>", "$p": {"%name%": "<i>"}}}"#,
    r#"{"b": {"tag": "strong"}}"#
)]
#[case::count(
    "<strong>3</strong> apples",
    "{1} <b>one</b> apple|]1,Inf[ <b>%count%</b> apples",
    r#"{"%count%": 3}"#,
    r#"{"b": {"tag": "strong"}}"#
)]
#[case::html_in_the_message_is_escaped(
    "&lt;script&gt;alert(1)&lt;/script&gt;&lt;img src=x onerror=alert(2)&gt; &quot;double&quot; &#039;single&#039;",
    r#"<script>alert(1)</script><img src=x onerror=alert(2)> "double" 'single'"#,
    "{}",
    r#"{"b": {"tag": "strong"}}"#
)]
#[case::entities_in_the_message_are_kept(
    "Tom &amp; Jerry &copy; 2026",
    "Tom &amp; Jerry &copy; 2026",
    "{}",
    "{}"
)]
#[case::undeclared_tag_is_escaped(
    "Hello &lt;em&gt;Fabien&lt;/em&gt; and <b>you</b>",
    "Hello <em>%name%</em> and <strong>you</strong>",
    r#"{"%name%": "Fabien"}"#,
    r#"{"strong": {"tag": "b"}}"#
)]
#[case::tag_names_are_case_sensitive(
    "Hello &lt;STRONG&gt;you&lt;/STRONG&gt;",
    "Hello <STRONG>you</STRONG>",
    "{}",
    r#"{"strong": {"tag": "b"}}"#
)]
#[case::tag_with_attributes_in_the_message_is_not_replaced(
    "Click &lt;link href=&quot;javascript:alert(1)&quot;&gt;here&lt;/link&gt;",
    r#"Click <link href="javascript:alert(1)">here</link>"#,
    "{}",
    r#"{"link": {"tag": "a", "attr": {"href": "/docs"}}}"#
)]
#[case::repeated_tags(
    "<strong>one</strong>, <strong>two</strong>",
    "<b>one</b>, <b>two</b>",
    "{}",
    r#"{"b": {"tag": "strong"}}"#
)]
#[case::nested_tags(
    r#"<a href="/docs">Read <strong>the docs</strong></a>"#,
    "<link>Read <b>the docs</b></link>",
    "{}",
    r#"{"link": {"tag": "a", "attr": {"href": "/docs"}}, "b": {"tag": "strong"}}"#
)]
#[case::nested_identical_tags(
    "<strong>bold <strong>bolder</strong></strong>",
    "<b>bold <b>bolder</b></b>",
    "{}",
    r#"{"b": {"tag": "strong"}}"#
)]
#[case::whitespace_inside_tags(
    "<strong>a</strong> b<br>c<br>",
    "<b >a</b > b<br />c<br/>",
    "{}",
    r#"{"b": {"tag": "strong"}, "br": {"tag": "br"}}"#
)]
#[case::void_element(
    "Line 1<br>Line 2",
    "Line 1<br>Line 2",
    "{}",
    r#"{"br": {"tag": "br"}}"#
)]
#[case::self_closing_tag(
    r#"Icon: <i class="icon"></i>"#,
    "Icon: <icon/>",
    "{}",
    r#"{"icon": {"tag": "i", "attr": {"class": "icon"}}}"#
)]
#[case::unclosed_tag_escapes_the_whole_message(
    "Hello &lt;strong&gt;Fabien",
    "Hello <strong>%name%",
    r#"{"%name%": "Fabien"}"#,
    r#"{"strong": {"tag": "b"}}"#
)]
#[case::unopened_tag_escapes_the_whole_message(
    "Hello Fabien&lt;/strong&gt;",
    "Hello %name%</strong>",
    r#"{"%name%": "Fabien"}"#,
    r#"{"strong": {"tag": "b"}}"#
)]
#[case::crossed_tags_escape_the_whole_message(
    "&lt;a&gt;x&lt;b&gt;y&lt;/a&gt;z&lt;/b&gt;",
    "<a>x<b>y</a>z</b>",
    "{}",
    r#"{"a": {"tag": "em"}, "b": {"tag": "strong"}}"#
)]
#[case::closed_void_element_escapes_the_whole_message(
    "Line 1&lt;br&gt;&lt;/br&gt;Line 2",
    "Line 1<br></br>Line 2",
    "{}",
    r#"{"br": {"tag": "br"}}"#
)]
fn testTrans(
    #[case] expected: &str,
    #[case] id: &str,
    #[case] parameters: &str,
    #[case] tags: &str,
) {
    assert_eq!(
        expected,
        trans(&identity(), id, &array(tags), &array(parameters), None)
    );
}

#[rstest]
#[case::html_string(r#"{"b": "<strong>"}"#, DEFINITION)]
#[case::tag_name_string(r#"{"b": "strong"}"#, DEFINITION)]
#[case::integer(r#"{"b": 42}"#, DEFINITION)]
#[case::empty_list(r#"{"b": {}}"#, DEFINITION)]
#[case::missing_tag(r#"{"b": {"attr": {"class": "x"}}}"#, DEFINITION)]
#[case::non_string_tag(r#"{"b": {"tag": 42}}"#, DEFINITION)]
#[case::unknown_key(r#"{"b": {"tag": "strong", "class": "x"}}"#, DEFINITION)]
#[case::non_array_attr(r#"{"b": {"tag": "strong", "attr": "x"}}"#, DEFINITION)]
#[case::invalid_item_in_a_list(r#"{"b": [{"tag": "strong"}, "em"]}"#, DEFINITION)]
#[case::integer_tag_name(
    r#"[{"tag": "strong"}]"#,
    r#"The "0" tag name must start with a letter and only contain letters, digits, "_" and "-"."#
)]
#[case::tag_name_with_a_space(r#"{"my tag": {"tag": "strong"}}"#, r#"The "my tag" tag name must start with a letter and only contain letters, digits, "_" and "-"."#)]
#[case::html_tag_with_brackets(
    r#"{"b": {"tag": "<strong>"}}"#,
    r#"The "b" tag has an invalid HTML tag name "<strong>"."#
)]
#[case::html_tag_with_a_space(
    r#"{"b": {"tag": "a href"}}"#,
    r#"The "b" tag has an invalid HTML tag name "a href"."#
)]
#[case::raw_text_element_script(
    r#"{"b": [{"tag": "span"}, {"tag": "script"}]}"#,
    r#"The "b" tag cannot use the "script" HTML element as its content is not escaped."#
)]
#[case::raw_text_element_style(
    r#"{"b": [{"tag": "span"}, {"tag": "style"}]}"#,
    r#"The "b" tag cannot use the "style" HTML element as its content is not escaped."#
)]
#[case::raw_text_element_iframe(
    r#"{"b": [{"tag": "span"}, {"tag": "iframe"}]}"#,
    r#"The "b" tag cannot use the "iframe" HTML element as its content is not escaped."#
)]
#[case::raw_text_element_noembed(
    r#"{"b": [{"tag": "span"}, {"tag": "noembed"}]}"#,
    r#"The "b" tag cannot use the "noembed" HTML element as its content is not escaped."#
)]
#[case::raw_text_element_noframes(
    r#"{"b": [{"tag": "span"}, {"tag": "noframes"}]}"#,
    r#"The "b" tag cannot use the "noframes" HTML element as its content is not escaped."#
)]
#[case::raw_text_element_noscript(
    r#"{"b": [{"tag": "span"}, {"tag": "noscript"}]}"#,
    r#"The "b" tag cannot use the "noscript" HTML element as its content is not escaped."#
)]
#[case::raw_text_element_xmp(
    r#"{"b": [{"tag": "span"}, {"tag": "xmp"}]}"#,
    r#"The "b" tag cannot use the "xmp" HTML element as its content is not escaped."#
)]
#[case::raw_text_element_plaintext(
    r#"{"b": [{"tag": "span"}, {"tag": "plaintext"}]}"#,
    r#"The "b" tag cannot use the "plaintext" HTML element as its content is not escaped."#
)]
#[case::raw_text_element_script_uppercase(
    r#"{"b": [{"tag": "span"}, {"tag": "SCRIPT"}]}"#,
    r#"The "b" tag cannot use the "SCRIPT" HTML element as its content is not escaped."#
)]
#[case::integer_attribute_name(
    r#"{"b": {"tag": "button", "attr": ["disabled"]}}"#,
    r#"The "b" tag has an invalid attribute name "0"."#
)]
#[case::attribute_name_with_a_space(
    r#"{"b": {"tag": "a", "attr": {"on click": "x"}}}"#,
    r#"The "b" tag has an invalid attribute name "on click"."#
)]
#[case::attribute_name_with_a_quote(
    r#"{"b": {"tag": "a", "attr": {"a\"b": "x"}}}"#,
    r#"The "b" tag has an invalid attribute name "a"b"."#
)]
#[case::array_attribute_value(r#"{"b": {"tag": "a", "attr": {"class": ["x", "y"]}}}"#, r#"The "class" attribute of the "b" tag must be a scalar, a stringable object or null, "array" given."#)]
fn testTransWithInvalidTags(#[case] tags: &str, #[case] message: &str) {
    let error = identity()
        .trans(b"Tom & Jerry", &array(tags), &PhpArray::new(), None, None)
        .unwrap_err();

    assert_eq!(
        "Symfony\\Component\\Translation\\Exception\\InvalidArgumentException",
        error.class
    );
    assert_eq!(message, error.message.to_string_lossy());
}

/// `createTranslator()`.
fn create_translator() -> Translator {
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    translator.add_loader("array", Arc::new(ArrayLoader));
    for (locale, messages) in [
        (
            "en",
            php_array![
                "welcome" => "Welcome to <b>%site%</b>",
                "from" => "From <b>%who%</b>",
                "world" => "the <world>"
            ],
        ),
        (
            "fr",
            php_array![
                "welcome" => "Bienvenue sur <b>%site%</b>",
                "from" => "De <b>%who%</b>",
                "world" => "le <monde>"
            ],
        ),
    ] {
        translator
            .add_resource("array", Value::Array(messages), locale, None)
            .unwrap();
    }
    translator
}

/// `createTranslator()` with the global parameter `%site%`.
fn with_site(site: impl Into<Value>) -> Arc<Translator> {
    let translator = create_translator();
    translator.add_global_parameter("%site%", site.into());
    Arc::new(translator)
}

/// `$translator->trans('welcome', ['b' => ['tag' => 'strong']])`.
fn welcome(translator: &HtmlTranslator) -> String {
    trans(translator, "welcome", &strong(), &PhpArray::new(), None)
}

#[test]
fn testTransTranslatesTranslatableParametersInTheGivenLocale() {
    let translator = HtmlTranslator::new(Arc::new(create_translator()));
    let parameters = php_array!["%who%" => message("world", PhpArray::new())];

    assert_eq!(
        "De <strong>le &lt;monde&gt;</strong>",
        trans(&translator, "from", &strong(), &parameters, Some("fr"))
    );
}

#[test]
fn testTransEscapesGlobalParameters() {
    assert_eq!(
        "Welcome to <strong>&lt;b&gt;pwn&lt;/b&gt;</strong>",
        welcome(&HtmlTranslator::new(with_site("<b>pwn</b>")))
    );
}

/// `createStub(LoggerInterface::class)`.
struct NullLogger;

impl LoggerInterface for NullLogger {
    fn log(&self, _level: LogLevel, _message: &str, _context: Context) {}
}

#[test]
fn testTransEscapesGlobalParametersThroughDecorators() {
    let logging = LoggingTranslator::new(with_site("<b>pwn</b>"), Arc::new(NullLogger));
    let translator = DataCollectorTranslator::new(Arc::new(logging));

    assert_eq!(
        "Welcome to <strong>&lt;b&gt;pwn&lt;/b&gt;</strong>",
        welcome(&HtmlTranslator::new(Arc::new(translator)))
    );
}

/// `new HtmlTranslator(new PseudoLocalizationTranslator(...))`.
fn pseudo_localized(translator: PseudoLocalizationTranslator) -> HtmlTranslator {
    let translator = Arc::new(translator);
    HtmlTranslator::with_translator(translator.clone())
        .with_global_parameters(move || translator.get_global_parameters())
}

#[test]
fn testTransEscapesGlobalParametersThroughPseudoLocalization() {
    let translator = PseudoLocalizationTranslator::new(
        with_site("<b>pwn</b>"),
        Options {
            accents: Some(false),
            expansion_factor: Some(1.0),
            brackets: Some(false),
            parse_html: Some(false),
            ..Options::default()
        },
    )
    .unwrap();

    assert_eq!(
        "Welcome to <strong>&lt;b&gt;pwn&lt;/b&gt;</strong>",
        welcome(&pseudo_localized(translator))
    );
}

#[test]
fn testTransTranslatesTranslatableGlobalParameters() {
    let translator = HtmlTranslator::new(with_site(message("world", PhpArray::new())));

    assert_eq!(
        "Bienvenue sur <strong>le &lt;monde&gt;</strong>",
        trans(
            &translator,
            "welcome",
            &strong(),
            &PhpArray::new(),
            Some("fr")
        )
    );
}

#[test]
fn testTransGivesPrecedenceToParametersOverGlobalParameters() {
    let translator = HtmlTranslator::new(with_site("global"));

    assert_eq!(
        "Welcome to <strong>&lt;i&gt;</strong>",
        trans(
            &translator,
            "welcome",
            &strong(),
            &php_array!["%site%" => "<i>"],
            None
        )
    );
}

#[test]
fn testTransGoesThroughTheDataCollector() {
    let translator = Arc::new(DataCollectorTranslator::new(Arc::new(create_translator())));

    assert_eq!(
        "Welcome to <strong>Symfony</strong>",
        trans(
            &HtmlTranslator::new(translator.clone()),
            "welcome",
            &strong(),
            &php_array!["%site%" => "Symfony"],
            None
        )
    );
    let ids: Vec<Value> = translator
        .get_collected_messages()
        .values()
        .filter_map(|message| message.as_array()?.get(&Key::from("id")).cloned())
        .collect();
    assert_eq!(vec![Value::from("welcome")], ids);
}

/// The test's translator that gives upper case.
struct Uppercase(Translator);

impl TranslatorInterface for Uppercase {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let translation = self.0.trans(id, parameters, domain, locale)?;
        Ok(PhpString::from(translation.as_bytes().to_ascii_uppercase()))
    }

    fn get_locale(&self) -> String {
        self.0.get_locale()
    }
}

#[test]
fn testTransGoesThroughCustomDecorators() {
    let translator = HtmlTranslator::with_translator(Arc::new(Uppercase(create_translator())));

    assert_eq!(
        "WELCOME TO <strong>SYMFONY</strong>",
        trans(
            &translator,
            "welcome",
            &array(r#"{"B": {"tag": "strong"}}"#),
            &php_array!["%site%" => "Symfony"],
            None
        )
    );
}

#[test]
fn testTransWithACharset() {
    let bytes = |value: &[u8]| Value::String(PhpString::from(value));
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    translator.add_loader("array", Arc::new(ArrayLoader));
    translator
        .add_resource(
            "array",
            Value::Array(php_array!["hello" => bytes(b"Caf\xE9 <b>%name%</b> &eacute;")]),
            "en",
            None,
        )
        .unwrap();

    let html = HtmlTranslator::new(Arc::new(translator))
        .with_charset("ISO-8859-1")
        .trans(
            b"hello",
            &php_array!["b" => php_array![
                "tag" => "strong",
                "attr" => php_array!["title" => bytes(b"\xE9")]
            ]],
            &php_array!["%name%" => bytes(b"Jos\xE9 & co")],
            None,
            None,
        )
        .unwrap();
    assert_eq!(
        b"Caf\xE9 <strong title=\"\xE9\">Jos\xE9 &amp; co</strong> &eacute;",
        html.as_bytes()
    );
}

#[test]
fn testTransWithPseudoLocalization() {
    let translator = PseudoLocalizationTranslator::with_translator(
        Arc::new(IdentityTranslator::new()),
        "Symfony\\Component\\Translation\\IdentityTranslator",
        Options {
            parse_html: Some(true),
            accents: Some(true),
            expansion_factor: Some(1.0),
            brackets: Some(false),
            ..Options::default()
        },
    )
    .unwrap();

    assert_eq!(
        "ĥéļļö\u{2003}<strong>ƒöö</strong>",
        trans(
            &pseudo_localized(translator),
            "hello <b>foo</b>",
            &strong(),
            &PhpArray::new(),
            None
        )
    );
}

#[rstest]
#[case::argument("Hello <b>&lt;i&gt;</b>!", "hello", php_array!["name" => "<i>"])]
#[case::plural_one("<b>1</b> item", "plural", php_array!["count" => 1_i64])]
#[case::plural_other("<b>1,234</b> items", "plural", php_array!["count" => 1234_i64])]
#[case::select("<b>She</b> replied", "select", php_array!["gender" => "female"])]
#[case::quoted_apostrophe(
    "It&#039;s <b>Fabien</b>",
    "apostrophe",
    php_array!["name" => "Fabien"]
)]
fn testTransWithIntlMessages(
    #[case] expected: &str,
    #[case] id: &str,
    #[case] parameters: PhpArray,
) {
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    translator.add_loader("array", Arc::new(ArrayLoader));
    translator
        .add_resource(
            "array",
            Value::Array(php_array![
                "hello" => "Hello <strong>{name}</strong>!",
                "plural" => "{count, plural, one {<strong>#</strong> item} other {<strong>#</strong> items}}",
                "select" => "{gender, select, female {<strong>She</strong> replied} other {<strong>They</strong> replied}}",
                "apostrophe" => "It''s <strong>{name}</strong>"
            ]),
            "en",
            Some(&format!("messages{INTL_DOMAIN_SUFFIX}")),
        )
        .unwrap();

    assert_eq!(
        expected,
        trans(
            &HtmlTranslator::new(Arc::new(translator)),
            id,
            &array(r#"{"strong": {"tag": "b"}}"#),
            &parameters,
            None
        )
    );
}
