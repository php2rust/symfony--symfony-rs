<?php
// Crawler::parseHtml5(): Dom\HTMLDocument::createFromString() copied into
// a DOMDocument by copyFromHtml5ToDom(). Each case: the tree (pre-order
// [type, name, attributes or data]) and saveHTML() of the document.
// Plain PHP image; loads upstream/symfony/dom-crawler/Crawler.php only.
// Output: crates/dom-crawler/tests/data/html5.json

require '/work/upstream/symfony/dom-crawler/Crawler.php';

use Symfony\Component\DomCrawler\Crawler;

$cases = [
    '<!DOCTYPE html><html><head><title>T</title></head><body><p>Hello</p></body></html>',
    '<p>no html element',
    'text only',
    '',
    '<!-- before --><html><body>x</body></html><!-- after -->',
    '<table><tr><td>1<td>2</table>',
    '<table>a<tr><td>1</td></tr>b</table>',
    '<p>One<p>Two<div>Three</div>',
    '<b><i>bold italic</b> italic</i>',
    '<ul><li>a<li>b</ul>',
    '<div id="x" class="a b" data-foo="bar" hidden>v</div>',
    '<div a="1" a="2">dup</div>',
    '<div "bad"="1" ok="2" 1x="3" x:y="4" -z="5">attrs</div>',
    '<svg viewBox="0 0 10 10"><foreignObject><p>in</p></foreignObject><path d="M0" xlink:href="#a"/><clipPath/></svg>',
    '<math><mi>x</mi><annotation-xml encoding="text/html"><b>y</b></annotation-xml></math>',
    '<template><p>inside</p></template><p>after</p>',
    '<script>if (a < b) { x = "</p>"; }</script><style>p > a {}</style>',
    '<noscript><p>no</p></noscript>',
    '<textarea>  <b>raw</b></textarea><title>a<b>c</title>',
    '<?php echo 1; ?><p>pi</p>',
    '<![CDATA[x]]><svg><![CDATA[y<z]]></svg>',
    '<p>&amp; &lt; &copy; &notanentity; &#65; &#x42; &#0;</p>',
    "<p>a\r\nb\rc\0d</p>",
    '<head><meta charset="utf-8"><link rel="x"></head><body><p>x</p></body><p>late</p>',
    '<html lang="en"><body class="c"><html data-x="1"><body data-y="2">merged</body></html>',
    '<frameset><frame src="a"></frameset>',
    '<form><input name="a"><form><input name="b"></form></form>',
    '<select><option>1<option>2<optgroup label="g"><option>3</select>',
    '<a href="x"><a href="y">nested</a></a>',
    '<p><div>block in p</div></p>',
    '<h1>a<h2>b</h1>c',
    '<image src="x">',
    '<isindex><xmp><b>x</b></xmp><plaintext><b>rest',
    '<button><button>x</button></button>',
    '<!DOCTYPE html><html><body><span>中文</span> é</body></html>',
    '<div><!--c1--><!---->text<!-- c2 --></div>',
    '<DIV CLASS="Up">Case</DIV><SVG><FOREIGNOBJECT/></SVG>',
    '<p>trailing',
    "  \n<p>leading space</p>",
    '<p><b id=1><i id=2><p>x<p>y',
    '<p><B class="a"><i title="<b>x</b>">y</i></B><textarea><b></textarea><!-- <b> --><script>"</b>"</script>',
    '<p><b c</strong><p>x',
    '<svg><b><font color="x">y</font></b></svg>',
    '<b/>x</b ><small>y</SMALL><bdo><code>z',
    '<table><b>x<tr><td><em>y</table>z',
    '<a><b><a>x</b>y',
    '<template><strong>x<p>y</template>',
];

function dump(DOMNode $n, array &$out): void
{
    foreach ($n->childNodes as $c) {
        if ($c instanceof DOMElement) {
            $attrs = [];
            foreach ($c->attributes as $a) {
                $attrs[] = [$a->nodeName, $a->value];
            }
            $out[] = ['element', $c->nodeName, $attrs, count($c->childNodes)];
            dump($c, $out);
        } elseif ($c instanceof DOMText) {
            $out[] = [$c instanceof DOMCdataSection ? 'cdata' : 'text', $c->data];
        } elseif ($c instanceof DOMComment) {
            $out[] = ['comment', $c->data];
        } elseif ($c instanceof DOMProcessingInstruction) {
            $out[] = ['pi', $c->target, $c->data];
        } else {
            $out[] = ['other', get_class($c)];
        }
    }
}

$parse = new ReflectionMethod(Crawler::class, 'parseHtml5');
$out = [];
foreach ($cases as $html) {
    $doc = $parse->invoke(new Crawler(), $html, 'UTF-8');
    $tree = [];
    dump($doc, $tree);
    $out[] = ['html' => $html, 'tree' => $tree, 'saveHTML' => $doc->saveHTML()];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_INVALID_UTF8_SUBSTITUTE), "\n";
