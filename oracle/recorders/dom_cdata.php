<?php
// saveXML() of CDATA sections (DOMDocument::createCDATASection()), for
// crates/translation/tests/data/cdata.json (scripts/record.sh dom-cdata).
// The tests of symfony-console read the same file.
//
// Each case: the data of the section, and the document that has it in its
// root element, with formatOutput = true.

$cases = [];
foreach ([
    'empty' => '',
    'plain' => '<source> & <target>',
    'end mark alone' => ']]>',
    'end mark between text' => 'a ]]> b',
    'two end marks' => ']]>]]>',
    'more brackets' => ']]]]>',
    'brackets at the end' => 'a]]',
    'only the last character' => '>',
] as $name => $data) {
    $document = new DOMDocument('1.0', 'UTF-8');
    $document->formatOutput = true;
    $root = $document->createElement('root');
    $root->appendChild($document->createCDATASection($data));
    $document->appendChild($root);
    $cases[$name] = ['data' => $data, 'xml' => $document->saveXML()];
}

echo json_encode($cases, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
