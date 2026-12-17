<?php
// CliDumper dumps of DOM objects, legacy and Dom\ (DOMCaster), for
// crates/var-dumper/tests/data/dom_dumps.json
// (scripts/record.sh var-dumper-dom).
//
// Each case is one CliDumper::dump() (no colours, no reference handles)
// of a fresh VarCloner's clone. The working directory is / so that a
// string load's document URI is "/". Only the official
// php:8.4.27-cli-bookworm image is needed: the classes are loaded from
// upstream/symfony/var-dumper.

spl_autoload_register(static function (string $class): void {
    $prefix = 'Symfony\\Component\\VarDumper\\';
    if (str_starts_with($class, $prefix)) {
        $file = __DIR__.'/../../upstream/symfony/var-dumper/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
        if (is_file($file)) {
            require $file;
        }
    }
});

use Symfony\Component\VarDumper\Cloner\VarCloner;
use Symfony\Component\VarDumper\Dumper\CliDumper;

chdir('/');

$cases = [];
$dump = static function (string $name, mixed $value) use (&$cases): void {
    $dumper = new CliDumper();
    $dumper->setColors(false);
    $cases[$name] = $dumper->dump((new VarCloner())->cloneVar($value)->withRefHandles(false), true);
};

$simple = '<foo><bar/></foo>';
$rich = '<r xmlns:a="urn:a" id="x" class="c d"><a:b a:at="1">t<i/></a:b><!--c--><?p d?><![CDATA[z]]><e>u</e></r>';
$html = '<!DOCTYPE html><title> A  b </title><p class="a b a" id=q>x&amp;<br>y<script>1<2</script></p>';

$dump('implementation', new DOMImplementation());
$doc = new DOMDocument();
$doc->loadXML($simple);
$dump('node', $doc->documentElement->firstChild);
$dump('document', $doc);
$modern = Dom\XMLDocument::createFromString($simple);
$dump('modern_node', $modern->documentElement->firstChild);
$dump('xml_document', $modern);
$dump('html_document', Dom\HTMLDocument::createFromString('<!DOCTYPE html><html><body><p>foo</p></body></html>'));
$dump('text', new DOMText('foo'));
$dump('modern_text', Dom\HTMLDocument::createEmpty()->createTextNode('foo'));
$dump('attr', new DOMAttr('attr', 'value'));
$dump('modern_attr', Dom\HTMLDocument::createEmpty()->createAttribute('attr'));
$dump('element', new DOMElement('foo'));
$dump('modern_element', Dom\HTMLDocument::createEmpty()->createElement('foo'));
$dump('document_type', (new DOMImplementation())->createDocumentType('html', 'publicId', 'systemId'));
$dump('modern_document_type', (new Dom\Implementation())->createDocumentType('html', 'publicId', 'systemId'));
$dump('processing_instruction', new DOMProcessingInstruction('target', 'data'));
$dump('modern_processing_instruction', Dom\HTMLDocument::createEmpty()->createProcessingInstruction('target', 'data'));
$dump('xpath', new DOMXPath(new DOMDocument()));
$dump('modern_xpath', new Dom\XPath(Dom\HTMLDocument::createEmpty()));

$doc = new DOMDocument();
$doc->loadXML($rich);
$dump('rich_document', $doc);
$dump('rich_element', $doc->documentElement);
$dump('rich_prefixed_element', $doc->documentElement->firstChild);
$dump('rich_text', $doc->documentElement->firstChild->firstChild);
$dump('rich_attributes', $doc->documentElement->attributes);
$modern = Dom\XMLDocument::createFromString($rich);
$dump('rich_xml_document', $modern);
$dump('rich_modern_element', $modern->documentElement);
$document = Dom\HTMLDocument::createFromString($html);
$dump('rich_html_document', $document);
$dump('rich_html_element', $document->body->firstChild);

echo json_encode($cases, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE), "\n";
