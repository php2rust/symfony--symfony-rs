//! Port of Tests/HtmlSanitizerAllTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//! Generated from the upstream data providers (run with PHP 8.3).
//!
//! Upstream: symfony/html-sanitizer Tests/HtmlSanitizerAllTest.php

use php2rs_rustfony_html_sanitizer::{HtmlSanitizer, HtmlSanitizerAction, HtmlSanitizerConfig};
use rstest::{fixture, rstest};

/// `createSanitizer()`.
#[fixture]
fn sanitizer() -> HtmlSanitizer {
    HtmlSanitizer::new(
        HtmlSanitizerConfig::new()
            .allow_static_elements()
            .allow_link_hosts(Some(&["trusted.com", "external.com"]))
            .allow_media_hosts(Some(&["trusted.com", "external.com"]))
            .allow_relative_links(true)
            .allow_relative_medias(true)
            .force_https_urls(true),
    )
}

#[rstest]
#[case::row_1(
    "<LINK REL=\"stylesheet\" HREF=\"javascript:alert('XSS');\">",
    "<link rel=\"stylesheet\" />"
)]
#[case::row_2(
    "<link rel=\"stylesheet\" href=\"http://trusted.com\" />",
    "<link rel=\"stylesheet\" href=\"https://trusted.com\" />"
)]
#[case::row_3(
    "<link rel=\"stylesheet\" href=\"http://untrusted.com\" />",
    "<link rel=\"stylesheet\" />"
)]
fn testSanitizeHead(sanitizer: HtmlSanitizer, #[case] input: &str, #[case] expected: &str) {
    assert_eq!(expected, sanitizer.sanitize_for("head", input));
}

#[rstest]
#[case::hello_world("hello world", "hello world")]
#[case::row_2("&lt;hello world&gt;", "&lt;hello world&gt;")]
#[case::row_3("< Hello", "&lt; Hello")]
#[case::row_4("Lorem & Ipsum", "Lorem &amp; Ipsum")]
#[case::plain_text(
    "Lorem \"ipsum\" 'dolor' > sit = amet + consectetur @ adipiscing `elit` ＜＞＋＝＠｀",
    "Lorem &#34;ipsum&#34; &#039;dolor&#039; &gt; sit &#61; amet &#43; consectetur &#64; adipiscing &#96;elit&#96; &#xFF1C;&#xFF1E;&#xFF0B;&#xFF1D;&#xFF20;&#xFF40;"
)]
#[case::line_breaks("Lorem\r\nipsum\rdolor\nsit\r\n", "Lorem\nipsum\ndolor\nsit\n")]
#[case::white_space(" \r\n\t", "")]
#[case::row_5("<unknown>Lorem ipsum</unknown>", "")]
#[case::row_6("<script>alert('ok');</script>", "")]
#[case::row_7(
    "javascript:/*--></title></style></textarea></script></xmp><svg/onload='+/\"/+/onmouseover=1/+/[*/[]/+alert(1)//'>",
    "javascript:/*--&gt;"
)]
#[case::row_8("<scr<script>ipt>alert(1)</script>", "")]
#[case::row_9("<scr<a>ipt>alert(1)</script>", "")]
#[case::row_10("<noscript>Lorem ipsum</noscript>", "")]
#[case::row_11(
    "<div>Lorem ipsum dolor sit amet, consectetur adipisicing elit.<script>alert('ok');</script></div>",
    "<div>Lorem ipsum dolor sit amet, consectetur adipisicing elit.</div>"
)]
#[case::row_12(
    "<a href=\"javascript:alert('ok')\">Lorem ipsum dolor sit amet, consectetur adipisicing elit.</a>",
    "<a>Lorem ipsum dolor sit amet, consectetur adipisicing elit.</a>"
)]
#[case::row_13(
    "<<a href=\"javascript:evil\"/>a href=\"javascript:evil\"/>",
    "&lt;<a>a href&#61;&#34;javascript:evil&#34;/&gt;</a>"
)]
#[case::row_14("<a href=\"javascript:alert('ok')\">Test</a>", "<a>Test</a>")]
#[case::row_15(
    "<a href=\"javascript://%0Aalert(document.cookie)\">Test</a>",
    "<a>Test</a>"
)]
#[case::row_16(
    "<a href=\"&#106;&#97;&#118;&#97;&#115;&#99;&#114;&#105;&#112;&#116;&#58;&#97;&#108;&#101;&#114;&#116;&#40;&#39;&#88;&#83;&#83;&#39;&#41;\">Lorem ipsum</a>",
    "<a>Lorem ipsum</a>"
)]
#[case::row_17(
    "<a href=\"java\\0&#14;\\t\\r\\n script:alert(\\'foo\\')\">Lorem ipsum</a>",
    "<a>Lorem ipsum</a>"
)]
#[case::row_18(
    "<a href= onmouseover=\"alert(\\'XSS\\');\">Lorem ipsum</a>",
    "<a>Lorem ipsum</a>"
)]
#[case::row_19(
    "<a href=\"http://trusted.com\" onclick=\"alert('ok')\">Test</a>",
    "<a href=\"https://trusted.com\">Test</a>"
)]
#[case::row_20(
    "<figure><img src=\"https://trusted.com/img/example.jpg\" onclick=\"alert('ok')\" /></figure>",
    "<figure><img src=\"https://trusted.com/img/example.jpg\" /></figure>"
)]
#[case::row_21(
    "<img src= onmouseover=\"alert('XSS');\" />",
    "<img src=\"onmouseover&#61;&#34;alert(&#039;XSS&#039;);&#34;\" />"
)]
#[case::row_22(
    "<<img src=\"javascript:evil\"/>iframe src=\"javascript:evil\"/>",
    "&lt;<img />iframe src&#61;&#34;javascript:evil&#34;/&gt;"
)]
#[case::row_23(
    "<<img src=\"javascript:evil\"/>img src=\"javascript:evil\"/>",
    "&lt;<img />img src&#61;&#34;javascript:evil&#34;/&gt;"
)]
#[case::row_24("<IMG SRC=\"javascript:alert('XSS');\">", "<img />")]
#[case::row_25("<IMG SRC=javascript:alert('XSS')>", "<img />")]
#[case::row_26("<IMG SRC=JaVaScRiPt:alert('XSS')>", "<img />")]
#[case::row_27("<IMG SRC=javascript:alert(&quot;XSS&quot;)>", "<img />")]
#[case::row_28("<IMG SRC=`javascript:alert(\"RSnake says, 'XSS'\")`>", "<img />")]
#[case::row_29(
    "<IMG \"\"\"><SCRIPT>alert(\"XSS\")</SCRIPT>\"\\>",
    "<img />&#34;\\&gt;"
)]
#[case::row_30("<IMG SRC=javascript:alert(String.fromCharCode(88,83,83))>", "<img />")]
#[case::row_31("<IMG SRC=# onmouseover=\"alert('xxs')\">", "<img src=\"#\" />")]
#[case::row_32(
    "<img src=x onerror=\"&#0000106&#0000097&#0000118&#0000097&#0000115&#0000099&#0000114&#0000105&#0000112&#0000116&#0000058&#0000097&#0000108&#0000101&#0000114&#0000116&#0000040&#0000039&#0000088&#0000083&#0000083&#0000039&#0000041\">",
    "<img src=\"x\" />"
)]
#[case::row_33(
    "<IMG SRC=&#106;&#97;&#118;&#97;&#115;&#99;&#114;&#105;&#112;&#116;&#58;&#97;&#108;&#101;&#114;&#116;&#40;&#39;&#88;&#83;&#83;&#39;&#41;>",
    "<img />"
)]
#[case::row_34(
    "<IMG SRC=&#0000106&#0000097&#0000118&#0000097&#0000115&#0000099&#0000114&#0000105&#0000112&#0000116&#0000058&#0000097&#0000108&#0000101&#0000114&#0000116&#0000040&#0000039&#0000088&#0000083&#0000083&#0000039&#0000041>",
    "<img />"
)]
#[case::row_35(
    "<IMG SRC=&#x6A&#x61&#x76&#x61&#x73&#x63&#x72&#x69&#x70&#x74&#x3A&#x61&#x6C&#x65&#x72&#x74&#x28&#x27&#x58&#x53&#x53&#x27&#x29>",
    "<img />"
)]
#[case::row_36("<IMG DYNSRC=\"javascript:alert('XSS')\">", "<img />")]
#[case::row_37("<IMG LOWSRC=\"javascript:alert('XSS')\">", "<img />")]
#[case::row_38("<IMG SRC='vbscript:msgbox(\\\"XSS\")'>", "<img />")]
#[case::row_39("<svg/onload=alert('XSS')>", "")]
#[case::row_40("<BGSOUND SRC=\"javascript:alert('XSS');\">", "<bgsound></bgsound>")]
#[case::row_41(
    "<BR SIZE=\"&{alert('XSS')}\">",
    "<br size=\"&amp;{alert(&#039;XSS&#039;)}\" />"
)]
#[case::row_42("<BR></br>", "<br /><br />")]
#[case::row_43(
    "<OBJECT TYPE=\"text/x-scriptlet\" DATA=\"http://xss.rocks/scriptlet.html\"></OBJECT>",
    ""
)]
#[case::row_44(
    "<EMBED SRC=\"http://ha.ckers.org/xss.swf\" AllowScriptAccess=\"always\"></EMBED>",
    ""
)]
#[case::row_45(
    "<EMBED SRC=\"data:image/svg+xml;base64,PHN2ZyB4bWxuczpzdmc9Imh0dH A6Ly93d3cudzMub3JnLzIwMDAvc3ZnIiB4bWxucz0iaHR0cDovL3d3dy53My5vcmcv MjAwMC9zdmciIHhtbG5zOnhsaW5rPSJodHRwOi8vd3d3LnczLm9yZy8xOTk5L3hs aW5rIiB2ZXJzaW9uPSIxLjAiIHg9IjAiIHk9IjAiIHdpZHRoPSIxOTQiIGhlaWdodD0iMjAw IiBpZD0ieHNzIj48c2NyaXB0IHR5cGU9InRleHQvZWNtYXNjcmlwdCI+YWxlcnQoIlh TUyIpOzwvc2NyaXB0Pjwvc3ZnPg==\" type=\"image/svg+xml\" AllowScriptAccess=\"always\"></EMBED>",
    ""
)]
#[case::row_46(
    "!<textarea>&lt;/textarea&gt;&lt;svg/onload=prompt`xs`&gt;</textarea>!",
    "!<textarea>&lt;/textarea&gt;&lt;svg/onload&#61;prompt&#96;xs&#96;&gt;</textarea>!"
)]
#[case::row_47(
    "＜script＞alert('ok');＜/script＞",
    "&#xFF1C;script&#xFF1E;alert(&#039;ok&#039;);&#xFF1C;/script&#xFF1E;"
)]
#[case::row_48("\"><svg/onload=confirm(1)>\"@x.y", "&#34;&gt;")]
#[case::row_49("<style>body { background: red; }</style>", "")]
#[case::row_50(
    "<div>Lorem ipsum dolor sit amet, consectetur.<style>body { background: red; }</style></div>",
    "<div>Lorem ipsum dolor sit amet, consectetur.</div>"
)]
#[case::row_51(
    "<img src=\"https://trusted.com/img/example.jpg\" style=\"position:absolute;top:0;left:0;width:9000px;height:9000px;\" />",
    "<img src=\"https://trusted.com/img/example.jpg\" style=\"position:absolute;top:0;left:0;width:9000px;height:9000px;\" />"
)]
#[case::row_52(
    "<a style=\"font-size: 40px; color: red;\">Lorem ipsum dolor sit amet, consectetur.</a>",
    "<a style=\"font-size: 40px; color: red;\">Lorem ipsum dolor sit amet, consectetur.</a>"
)]
#[case::row_53(
    "Lorem ipsum dolor sit amet, consectetur<!--if[true]> <script>alert(1337)</script> -->",
    "Lorem ipsum dolor sit amet, consectetur"
)]
#[case::row_54(
    "Lorem ipsum<![CDATA[ <!-- ]]> <script>alert(1337)</script> <!-- -->",
    "Lorem ipsum  "
)]
#[case::row_55("Lorem ipsum<?div x?>foo", "Lorem ipsumfoo")]
#[case::row_56("<abbr>Lorem ipsum</abbr>", "<abbr>Lorem ipsum</abbr>")]
#[case::row_57("<a>Lorem ipsum</a>", "<a>Lorem ipsum</a>")]
#[case::row_58(
    "<a href=\"http://trusted.com/index.html#this:stuff\">Lorem ipsum</a>",
    "<a href=\"https://trusted.com/index.html#this:stuff\">Lorem ipsum</a>"
)]
#[case::row_59(
    "<a href=\"https://trusted.com\" title=\"Link title\">Lorem ipsum</a>",
    "<a href=\"https://trusted.com\" title=\"Link title\">Lorem ipsum</a>"
)]
#[case::row_60(
    "<a href=\"https://untrusted.com\" title=\"Link title\">Lorem ipsum</a>",
    "<a title=\"Link title\">Lorem ipsum</a>"
)]
#[case::row_61(
    "<a href=\"https://external.com\" title=\"Link title\">Lorem ipsum</a>",
    "<a href=\"https://external.com\" title=\"Link title\">Lorem ipsum</a>"
)]
#[case::row_62(
    "<a href=\"mailto:test&#64;gmail.com\" title=\"Link title\">Lorem ipsum</a>",
    "<a href=\"mailto:test&#64;gmail.com\" title=\"Link title\">Lorem ipsum</a>"
)]
#[case::row_63(
    "<a href=\"mailto:infobot@example.com?body=send%20current-issue%0D%0Asend%20index\" title=\"Link title\">Lorem ipsum</a>",
    "<a href=\"mailto:infobot&#64;example.com?body&#61;send%20current-issue%0D%0Asend%20index\" title=\"Link title\">Lorem ipsum</a>"
)]
#[case::row_64(
    "<a href=\"https://trusted.com/?q=%E2%80%AD%80\" title=\"Link title\">Lorem ipsum</a>",
    "<a title=\"Link title\">Lorem ipsum</a>"
)]
#[case::row_65(
    "<blockquote>Lorem ipsum</blockquote>",
    "<blockquote>Lorem ipsum</blockquote>"
)]
#[case::row_66(
    "Lorem ipsum <br>dolor sit amet <br />consectetur adipisicing.",
    "Lorem ipsum <br />dolor sit amet <br />consectetur adipisicing."
)]
#[case::row_67("<code>Lorem ipsum</code>", "<code>Lorem ipsum</code>")]
#[case::row_68("<dd>Lorem ipsum</dd>", "<dd>Lorem ipsum</dd>")]
#[case::row_69("<del>Lorem ipsum</del>", "<del>Lorem ipsum</del>")]
#[case::row_70("<details>Lorem ipsum</details>", "<details>Lorem ipsum</details>")]
#[case::row_71(
    "<details open>Lorem ipsum</details>",
    "<details open>Lorem ipsum</details>"
)]
#[case::row_72(
    "<details open=\"foo\">Lorem ipsum</details>",
    "<details open=\"foo\">Lorem ipsum</details>"
)]
#[case::row_73(
    "<div>Lorem ipsum dolor sit amet, consectetur adipisicing elit.</div>",
    "<div>Lorem ipsum dolor sit amet, consectetur adipisicing elit.</div>"
)]
#[case::row_74("<dl>Lorem ipsum</dl>", "<dl>Lorem ipsum</dl>")]
#[case::row_75("<dt>Lorem ipsum</dt>", "<dt>Lorem ipsum</dt>")]
#[case::row_76("<em>Lorem ipsum</em>", "<em>Lorem ipsum</em>")]
#[case::row_77(
    "<figcaption>Lorem ipsum</figcaption>",
    "<figcaption>Lorem ipsum</figcaption>"
)]
#[case::row_78("<figure>Lorem ipsum</figure>", "<figure>Lorem ipsum</figure>")]
#[case::row_79("<h1>Lorem ipsum</h1>", "<h1>Lorem ipsum</h1>")]
#[case::row_80("<h2>Lorem ipsum</h2>", "<h2>Lorem ipsum</h2>")]
#[case::row_81("<h3>Lorem ipsum</h3>", "<h3>Lorem ipsum</h3>")]
#[case::row_82("<h4>Lorem ipsum</h4>", "<h4>Lorem ipsum</h4>")]
#[case::row_83("<h5>Lorem ipsum</h5>", "<h5>Lorem ipsum</h5>")]
#[case::row_84("<h6>Lorem ipsum</h6>", "<h6>Lorem ipsum</h6>")]
#[case::row_85("<hr />", "<hr />")]
#[case::row_86(
    "<img src=\"/img/example.jpg\" alt=\"Image alternative text\" title=\"Image title\" height=\"150\" width=\"300\">",
    "<img src=\"/img/example.jpg\" alt=\"Image alternative text\" title=\"Image title\" height=\"150\" width=\"300\" />"
)]
#[case::row_87(
    "<img src=\"http://trusted.com/img/example.jpg\" alt=\"Image alternative text\" title=\"Image title\" />",
    "<img src=\"https://trusted.com/img/example.jpg\" alt=\"Image alternative text\" title=\"Image title\" />"
)]
#[case::row_88(
    "<img src=\"http://untrusted.com/img/example.jpg\" alt=\"Image alternative text\" title=\"Image title\" />",
    "<img alt=\"Image alternative text\" title=\"Image title\" />"
)]
#[case::row_89("<img />", "<img />")]
#[case::row_90("<img title=\"\" />", "<img title />")]
#[case::row_91("<i>Lorem ipsum</i>", "<i>Lorem ipsum</i>")]
#[case::row_92("<i></i>", "<i></i>")]
#[case::row_93("<li>Lorem ipsum</li>", "<li>Lorem ipsum</li>")]
#[case::row_94("<mark>Lorem ipsum</mark>", "<mark>Lorem ipsum</mark>")]
#[case::row_95("<ol>Lorem ipsum</ol>", "<ol>Lorem ipsum</ol>")]
#[case::row_96("<p>Lorem ipsum</p>", "<p>Lorem ipsum</p>")]
#[case::row_97("<pre>Lorem ipsum</pre>", "<pre>Lorem ipsum</pre>")]
#[case::row_98("<q>Lorem ipsum</q>", "<q>Lorem ipsum</q>")]
#[case::row_99("<rp>Lorem ipsum</rp>", "<rp>Lorem ipsum</rp>")]
#[case::row_100("<rt>Lorem ipsum</rt>", "<rt>Lorem ipsum</rt>")]
#[case::row_101("<ruby>Lorem ipsum</ruby>", "<ruby>Lorem ipsum</ruby>")]
#[case::row_102("<small>Lorem ipsum</small>", "<small>Lorem ipsum</small>")]
#[case::row_103("<span>Lorem ipsum</span>", "<span>Lorem ipsum</span>")]
#[case::row_104("<strong>Lorem ipsum</strong>", "<strong>Lorem ipsum</strong>")]
#[case::row_105("<summary>Lorem ipsum</summary>", "<summary>Lorem ipsum</summary>")]
#[case::row_106(
    "<time datetime=\"2018-12-25 00:00\">Lorem ipsum</time>",
    "<time datetime=\"2018-12-25 00:00\">Lorem ipsum</time>"
)]
#[case::row_107("<b>Lorem ipsum</b>", "<b>Lorem ipsum</b>")]
#[case::row_108("<sub>Lorem ipsum</sub>", "<sub>Lorem ipsum</sub>")]
#[case::row_109("<sup>Lorem ipsum</sup>", "<sup>Lorem ipsum</sup>")]
#[case::row_110("<table>Lorem ipsum</table>", "Lorem ipsum<table></table>")]
#[case::row_111("<ul>Lorem ipsum</ul>", "<ul>Lorem ipsum</ul>")]
fn testSanitizeBody(sanitizer: HtmlSanitizer, #[case] input: &str, #[case] expected: &str) {
    assert_eq!(expected, sanitizer.sanitize(input));
}

#[rstest]
#[case::row_1("<caption>Lorem ipsum</caption>", "<caption>Lorem ipsum</caption>")]
#[case::row_2("<tbody>Lorem ipsum</tbody>", "<tbody></tbody>")]
#[case::row_3("<td>Lorem ipsum</td>", "<tbody><tr><td>Lorem ipsum</td></tr></tbody>")]
#[case::row_4("<tfoot>Lorem ipsum</tfoot>", "<tfoot></tfoot>")]
#[case::row_5("<thead>Lorem ipsum</thead>", "<thead></thead>")]
#[case::row_6("<th>Lorem ipsum</th>", "<tbody><tr><th>Lorem ipsum</th></tr></tbody>")]
#[case::row_7("<tr>Lorem ipsum</tr>", "<tbody><tr></tr></tbody>")]
fn testSanitizeTable(sanitizer: HtmlSanitizer, #[case] input: &str, #[case] expected: &str) {
    assert_eq!(expected, sanitizer.sanitize_for("table", input));
}

#[rstest]
#[case::row_1("<BODY BACKGROUND=\"javascript:alert('XSS')\">", "<body></body>")]
fn testSanitizeHtml(sanitizer: HtmlSanitizer, #[case] input: &str, #[case] expected: &str) {
    assert_eq!(expected, sanitizer.sanitize_for("html", input));
}

#[rstest]
#[case::row_1(
    "caption",
    "<b>Lorem</b> ipsum<td>dolor</td>",
    "<b>Lorem</b> ipsumdolor"
)]
#[case::row_2("col", "<b>Lorem</b> ipsum", "<b>Lorem</b> ipsum")]
#[case::row_3("colgroup", "<col span=\"2\" />Lorem ipsum", "<col span=\"2\" />")]
#[case::row_4("image", "<b>Lorem</b> ipsum", "<b>Lorem</b> ipsum")]
#[case::row_5("plaintext", "<b>Lorem</b> ipsum", "&lt;b&gt;Lorem&lt;/b&gt; ipsum")]
#[case::row_6(
    "tbody",
    "<tr><td>Lorem ipsum</td></tr>",
    "<tr><td>Lorem ipsum</td></tr>"
)]
#[case::row_7("td", "<b>Lorem</b> ipsum<td>dolor</td>", "<b>Lorem</b> ipsumdolor")]
#[case::row_8(
    "tfoot",
    "<tr><td>Lorem ipsum</td></tr>",
    "<tr><td>Lorem ipsum</td></tr>"
)]
#[case::row_9("th", "<b>Lorem</b> ipsum", "<b>Lorem</b> ipsum")]
#[case::row_10(
    "thead",
    "<tr><th>Lorem ipsum</th></tr>",
    "<tr><th>Lorem ipsum</th></tr>"
)]
#[case::row_11("tr", "<td>Lorem</td><th>ipsum</th>", "<td>Lorem</td><th>ipsum</th>")]
#[case::row_12("div", "<frameset>", "")]
#[case::row_13(
    "section",
    r#"<frameset><frame src="https://trusted.com/"></frameset><b>Lorem</b> ipsum"#,
    "<b>Lorem</b> ipsum"
)]
#[case::row_14("p", "<!-- Lorem --> <frameset></frameset>ipsum", " ipsum")]
fn testSanitizeForContext(
    sanitizer: HtmlSanitizer,
    #[case] context: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, sanitizer.sanitize_for(context, input));
}

#[test]
fn testIFrameDefaultsAreSafe() {
    let sanitizer = HtmlSanitizer::new(HtmlSanitizerConfig::new().allow_element("iframe", "*"));
    let input = r#"<iframe src="javascript:alert()" onload="alert()" srcdoc="<script>alert()</script>">XSS</iframe>"#;
    assert_eq!("<iframe>XSS</iframe>", sanitizer.sanitize(input));

    let sanitizer = HtmlSanitizer::new(
        HtmlSanitizerConfig::new()
            .allow_element("iframe", "*")
            .allow_attribute("srcdoc", "iframe")
            .force_attribute("iframe", "sandbox", ""),
    );
    let input = r#"<iframe src="javascript:alert()" onload="alert()" srcdoc="<script>alert()</script>">XSS-prevented by sandbox</iframe>"#;
    assert_eq!(
        r#"<iframe srcdoc="&lt;script&gt;alert()&lt;/script&gt;" sandbox>XSS-prevented by sandbox</iframe>"#,
        sanitizer.sanitize(input)
    );
}

#[test]
fn testUnlimitedLength() -> Result<(), Box<dyn std::error::Error>> {
    let sanitizer = HtmlSanitizer::new(HtmlSanitizerConfig::new().with_max_input_length(-1)?);
    let input = "a".repeat(10_000_000);
    assert_eq!(input.len(), sanitizer.sanitize(&input).len());
    Ok(())
}

#[test]
fn testBlockByDefault() {
    let config = HtmlSanitizerConfig::new()
        .default_action(HtmlSanitizerAction::Block)
        .allow_element("p", []);
    let sanitizer = HtmlSanitizer::new(config);
    assert_eq!(
        "<p>Hello</p>",
        sanitizer.sanitize(r#"<foo><div><p><a target="_blank">Hello</a></p></div></foo>"#)
    );
}

#[test]
fn testAllowByDefault() {
    let config = HtmlSanitizerConfig::new()
        .default_action(HtmlSanitizerAction::Allow)
        .allow_element("p", [])
        .drop_element("span");
    let sanitizer = HtmlSanitizer::new(config);
    assert_eq!(
        "<foo><div><p><a>Hello</a></p></div></foo>",
        sanitizer.sanitize(
            r#"<foo data-attr="value"><div class="foo"><p><a target="_blank">Hello<span> World</span></a></p></div></foo>"#
        )
    );
}

#[test]
fn testAllowByDefaultSkipsComments() {
    let config = HtmlSanitizerConfig::new().default_action(HtmlSanitizerAction::Allow);
    let sanitizer = HtmlSanitizer::new(config);
    assert_eq!(
        "a<p>b</p>d",
        sanitizer.sanitize("a<!-- secret --><p>b<?php echo 1 ?></p><![CDATA[c]]>d")
    );
}

#[rstest]
#[case::drop(HtmlSanitizerAction::Drop, "<p>Hello</p>")]
#[case::block(HtmlSanitizerAction::Block, "<p>Hello</p>")]
#[case::allow(HtmlSanitizerAction::Allow, "<p>Hello</p><svg></svg>")]
fn testDroppedElementsOfTheOtherContext(
    #[case] default_action: HtmlSanitizerAction,
    #[case] expected_body: &str,
) {
    let sanitizer = HtmlSanitizer::new(
        HtmlSanitizerConfig::new()
            .default_action(default_action)
            .allow_element("p", [])
            .drop_element("script")
            .drop_element("style")
            .drop_element("title"),
    );
    assert_eq!(expected_body, sanitizer.sanitize("<title>Foo</title><style>p{color:red}</style><p>Hello<script>alert(1)</script></p><svg><style>p{color:red}</style></svg>"));
    assert_eq!(
        "",
        sanitizer.sanitize_for(
            "head",
            "<title>Foo</title><style>p{color:red}</style><script>alert(1)</script>"
        )
    );
}

#[rstest]
#[case::drop(HtmlSanitizerAction::Drop, "<p>Hello</p>", "<title>Foo</title>")]
#[case::block(
    HtmlSanitizerAction::Block,
    "p{color:red}<p>Hello</p>",
    "alert(1)<title>Foo</title>"
)]
#[case::allow(
    HtmlSanitizerAction::Allow,
    "p{color:red}<p>Hello</p>",
    "alert(1)<title>Foo</title>"
)]
fn testBlockedElementsOfTheOtherContext(
    #[case] default_action: HtmlSanitizerAction,
    #[case] expected_body: &str,
    #[case] expected_head: &str,
) {
    let sanitizer = HtmlSanitizer::new(
        HtmlSanitizerConfig::new()
            .default_action(default_action)
            .allow_element("p", [])
            .allow_element("title", [])
            .block_element("script")
            .block_element("style"),
    );
    assert_eq!(
        expected_body,
        sanitizer.sanitize("<style>p{color:red}</style><p>Hello</p>")
    );
    assert_eq!(
        expected_head,
        sanitizer.sanitize_for("head", "<script>alert(1)</script><title>Foo</title>")
    );
}
