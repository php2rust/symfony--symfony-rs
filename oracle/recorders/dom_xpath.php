<?php
// DOMXPath::evaluate() on HTML documents (DOMDocument::loadHTML()): the
// nodes (by pre-order position, document node 0) and string values, or
// the scalar, or the warnings. Plain PHP image; loads no package.
// Output: crates/dom-xpath/tests/data/xpath.json

$documents = [
    <<<'HTML'
    <!DOCTYPE html>
    <html lang="en"><head><title>Test</title><script>var a = 1 < 2;</script></head>
    <body class="main page">
      <!-- a comment -->
      <div id="first" class="box red" data-n="3">One <b>bold</b> two</div>
      <div id="second" class="box">Two<p lang="fr-CA">Bonjour</p></div>
      <ul><li>1</li><li class="odd">2</li><li>3</li><li class="odd">4</li><li>5</li></ul>
      <p><a href="/foo" title="Foo">Foo</a> <a href="http://example.com/bar">Bar</a> <a name="x">x</a></p>
      <form action="/go"><input type="text" name="q" value="hello"><input type="checkbox" name="c" checked><select name="s"><option value="1">1</option><option value="2" selected>2</option></select><textarea name="t">Text</textarea></form>
      <span>  spaced   out  </span><em></em>
    </body></html>
    HTML,
    '<div><p>a</p><p>b<span>c</span></p><p>d</p></div>',
];

$expressions = [
    '/', '/html', '//div', '//div[1]', '//div[2]', '//div[last()]', '//li[position() > 2]', '//li[last() - 1]',
    '//li[2]', '(//li)[2]', '(//li)[last()]', '//ul/li[@class="odd"]', '//li[not(@class)]', '//*[@id]', '//@id', '//@class',
    '//div/@*', '//body/*', '//body/node()', '//body/text()', '//comment()', '//text()', '//script/text()', '//processing-instruction()',
    'count(//li)', 'count(//*)', 'count(//@*)', 'sum(//li)', 'string(//title)', 'string(//div)', 'string(/)', '//div[@id="first"]/b',
    "//*[contains(concat(' ', normalize-space(@class), ' '), ' box ')]", "descendant-or-self::div[@id = 'second']",
    "descendant-or-self::*[@class and contains(concat(' ', normalize-space(@class), ' '), ' red ')]",
    "//li[(count(preceding-sibling::*) + 1) mod 2 = 1]", "//li[(count(following-sibling::*) + 1) = 1]",
    "//p[starts-with(@lang, 'fr')]", "//*[ancestor-or-self::*[@lang][1][@lang = 'fr' or starts-with(@lang, 'fr-')]]",
    '//a[@href]', "//a[starts-with(@href, 'http')]", "//a[substring(@href, string-length(@href) - 2) = 'bar']",
    '//b/ancestor::*', '//b/ancestor-or-self::*', '//b/parent::div', '//b/..', '//b/following::*', '//b/preceding::*',
    '//b/following-sibling::node()', '//b/preceding-sibling::node()', '//li[3]/preceding-sibling::li', '//li[3]/preceding-sibling::li[1]',
    '//li[3]/following-sibling::li[1]', '//li/self::li[@class]', '//div/descendant::*', '//div/descendant::text()',
    '//div[@id="first"]/@class/..', '//div[@id="first"]/@*/following::b', '//div[@id="first"]/@data-n/preceding::title',
    '//div/@id | //li[1]', '//li[1] | //div', '//input[@type="checkbox"][@checked]', '//select/option[@selected]/@value',
    '//form//*[@name]', 'name(//body/*[1])', 'local-name(//@data-n)', 'namespace-uri(//div)', 'name(//comment())',
    '//div/namespace::*', 'count(//div[1]/namespace::xml)', 'name(//div[1]/namespace::*)', 'string(//div[1]/namespace::*)',
    '//span[normalize-space(.) = "spaced out"]', 'string-length(//span)', 'normalize-space(//span)', 'translate(//title, "est", "EST")',
    'substring-before("a,b,c", ",")', 'substring-after("a,b,c", ",")', 'substring-after("abc", "")', 'substring("12345", 2)',
    'substring("12345", 1.5, 2.6)', 'substring("12345", -1, 3)', 'concat("a", 1, true(), //title)', 'boolean(//nothing)', 'not(//li)',
    'true() and false()', '1 or 0', '1 = 1.0', '"1" = 1', '//li = 3', '//li != 3', '//li > 4', '//li < 1', '//li = "2"', '//li = //li',
    '//li != //li', '//nothing = //nothing', '//nothing != ""', 'true() = //li', 'false() = //nothing', '//div = "Two"',
    '1 + 2 * 3', '7 mod 3', '-7 mod 3', '7 mod -3', '5 div 2', '-(3)', '- - 3', '1 div 0', '0 div 0', '-1 div 0', '0.5 * 3',
    'floor(2.5)', 'ceiling(2.1)', 'round(2.5)', 'round(-2.5)', 'round(-0.2)', 'number("  12.5 ")', 'number("abc")', 'number("")',
    'number(true())', 'number(//li[2])', 'string(1 div 3)', 'string(100)', 'string(-0.0001)', 'string(1e10)', 'string(true())',
    'lang("en")', '//p[lang("fr")]', 'id("first")', 'id("first second")', '//*[@id = "second"]/p/text()', '//em/text()',
    'string(//em)', '//title[.="Test"]', '//title[. = "Test" and string-length(.) = 4]', '//li[. > 2][. < 5]', '//li[position() = last()]',
    '//li[last()][1]', '(//li | //div)[3]', '//*[self::li or self::div][2]', '//div[.//b]', '//div[count(*) = 1]', '//body/*[3]/li[2]',
    '/html/body/ul/li', 'html/body/ul/li', 'li', './/li', '.', '..', '*', '@lang', '/descendant::li[1]', 'descendant::li[1]',
    '//li[1]/following::li[last()]', '//ul/li[2]/preceding::*[1]', '//div[2]/p/ancestor::*[2]', '//text()[normalize-space() = "x"]',
    '//a[text() = "Foo"]/@title', '//*[local-name() = "a"]', '//*[name() = "input"][2]',
    // number to string
    'string(123456789012)', 'string(2147483646)', 'string(2147483647)', 'string(2147483648)', 'string(-2147483647)', 'string(-2147483648)', 'string(1000000000000000)', 'string(99999999999999999999)', 'string(1000000000)', 'string(1000000000.5)', 'string(999999999.5)', 'string(100000.5)', 'string(1234567.25)', 'string(0.0001)', 'string(0.00001)', 'string(0.000009)', 'string(0.000123456789)', 'string(-1234.5678)', 'string(1e20)', 'string(1e-7)', 'string(1 div 7)', 'string(100 div 7)', 'string(1e9 div 7)', 'string(1.7976931348623157e308)', 'string(0.1 + 0.2)', 'string(123.456)', 'string(-0.000001)', 'string(1 div 3 * 1000000000000)',
    'number("1e3")', 'number(" +5 ")', 'number("-.5")', 'number("5.")', 'number(".")', 'number("1e")', 'number("1E-2")', 'number("- 1")', 'number("0x10")',
    // errors
    '//li[', '//li]', '', 'foo:bar', 'bogus()', '$v', 'count(1)', '1 | 2', 'string(1, 2)', 'concat("a")', '//li/', '@', '//@', '1 +',
    'processing-instruction(1)', 'child::', 'nope::li', '//li[1]]', '"unterminated', 'li[@class=]', 'name(1)', '//li[position()',
];

$contextCases = [
    ['//b', 'following-sibling::text()'], ['//b', '..'], ['//b', 'ancestor::*[1]'], ['//div[1]/@class', '..'], ['//div[1]/@class', 'string(.)'],
    ['//ul', 'li[2]'], ['//ul', './/li[last()]'], ['//ul', '//li[1]'], ['//li[3]', 'position()'], ['//li[3]', 'preceding-sibling::*'],
    ['//div[1]/@class', 'following::*[1]'], ['//div[1]/@class', 'preceding::*[1]'], ['//div[1]/@class', 'self::node()'],
    ['//div[1]/@class', 'name()'], ['//title/text()', 'string(.)'], ['//title/text()', '../..'],
];

function pre(DOMNode $doc): array
{
    $order = [];
    $walk = function (DOMNode $n) use (&$walk, &$order) {
        $order[] = $n;
        foreach ($n->childNodes ?? [] as $c) {
            $walk($c);
        }
    };
    $walk($doc);
    return $order;
}

function describe(DOMNode|DOMNameSpaceNode $node, array $order, DOMXPath $x): array
{
    if ($node instanceof DOMAttr) {
        $ref = ['attribute', array_search($node->ownerElement, $order, true), $node->nodeName];
    } elseif ($node instanceof DOMNameSpaceNode) {
        return ['ref' => ['namespace', array_search($node->parentNode, $order, true), $node->prefix], 'string' => $node->nodeValue];
    } else {
        $ref = ['node', array_search($node, $order, true)];
    }
    return ['ref' => $ref, 'string' => $x->evaluate('string(.)', $node)];
}

function result($r, array $order, DOMXPath $x, array $warnings): array
{
    if ($warnings) {
        return ['warnings' => $warnings];
    }
    if ($r instanceof DOMNodeList) {
        $nodes = [];
        foreach ($r as $n) {
            $nodes[] = describe($n, $order, $x);
        }
        return ['nodes' => $nodes];
    }
    if (is_float($r)) {
        if (is_nan($r)) {
            return ['number' => 'NAN'];
        }
        if (is_infinite($r)) {
            return ['number' => $r > 0 ? 'INF' : '-INF'];
        }
        return ['number' => $r, 'negative_zero' => 0.0 === $r && '-0' === (string) $r];
    }
    if (is_bool($r)) {
        return ['boolean' => $r];
    }
    return ['string' => $r];
}

$warnings = [];
set_error_handler(function ($no, $msg) use (&$warnings) {
    $warnings[] = preg_replace('/^DOMXPath::evaluate\(\): /', '', $msg);
    return true;
});

$out = ['documents' => [], 'cases' => []];
foreach ($documents as $i => $html) {
    $doc = new DOMDocument();
    libxml_use_internal_errors(true);
    $doc->loadHTML($html);
    libxml_clear_errors();
    libxml_use_internal_errors(false);
    $out['documents'][] = $html;
    $order = pre($doc);
    $x = new DOMXPath($doc);
    foreach ($expressions as $e) {
        $warnings = [];
        $r = $x->evaluate($e);
        $out['cases'][] = ['document' => $i, 'expression' => $e, 'context' => null] + result($r, $order, $x, $warnings);
    }
    if (0 === $i) {
        foreach ($contextCases as [$select, $e]) {
            $node = $x->query($select)->item(0);
            $warnings = [];
            $r = $x->evaluate($e, $node);
            $out['cases'][] = ['document' => $i, 'expression' => $e, 'context' => describe($node, $order, $x)['ref']] + result($r, $order, $x, $warnings);
        }
    }
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION), "\n";
