<?php
// Dom\HTMLDocument trees as symfony/html-sanitizer's NativeParser reads
// them: createFromString() of a document whose body is the input, and
// innerHTML of an element. Each case: [context or null, html, tree]; a
// tree is a list of texts and [name, attributes, children].
// Plain PHP image.
// Output: crates/php-html5/tests/data/trees.json

$documents = [
    '<p>One<p>Two',
    // a template's contents are not its child nodes
    '<template><b>x</b></template>y',
    '<div><template>z<template>y</template></template></div>',
    // lexbor loses <image> directly in a table, not elsewhere
    '<image src="1">a',
    '<table><image src="1">a</table>',
    '<table><img src="1">a</table>',
    '<table><tr><image src="1"><b>k</b></tr></table>',
    '<table><tr><td><image src="1"></td></tr></table>',
    '<table>a<image><i>x</i><image></table><image>',
    '<table><tbody><IMAGE><img></table>',
    '<table><caption><image></caption></table>',
    '<table><b><image>c</table>',
    '<svg><image /></svg><image>',
    // text in a column group
    '<table><colgroup> a b </table>',
    "\u{FEFF}x",
];
$fragments = [
    ['colgroup', ' <col> '],
    ['colgroup', ' Lorem <col> ipsum '],
    ['td', "\u{FEFF}x"],
    ['td', '<template>x</template>'],
    ['tr', '<image src="1"><td><image src="2">'],
    ['tbody', '<image src="1">x'],
    ['caption', '<image src="1">x'],
    ['plaintext', '<b>x</plaintext>'],
];

function tree(Dom\Node $node): array
{
    $out = [];
    foreach ($node->childNodes as $child) {
        if ($child instanceof Dom\Element) {
            $attributes = [];
            foreach ($child->attributes as $attribute) {
                $attributes[] = [$attribute->name, $attribute->value];
            }
            $out[] = [strtolower($child->tagName), $attributes, tree($child)];
        } elseif ($child instanceof Dom\Text) {
            $out[] = $child->data;
        }
    }

    return $out;
}

$out = [];
foreach ($documents as $html) {
    $document = Dom\HTMLDocument::createFromString('<!DOCTYPE html><body>'.$html, LIBXML_NOERROR, 'UTF-8');
    $out[] = [null, $html, tree($document->body)];
}
foreach ($fragments as [$context, $html]) {
    $element = Dom\HTMLDocument::createEmpty()->createElement($context);
    $element->innerHTML = $html;
    $out[] = [$context, $html, tree($element)];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
