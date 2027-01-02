<?php
// The methods of Twig\TemplateWrapper, and of the Twig\Template that its
// unwrap() gives, that PHP code calls on a loaded template (scripts/record.sh twig-template-wrapper).
// crates/twig-bridge/tests/template_wrapper_recorded.rs has the same
// templates.
// Output: crates/twig-bridge/tests/data/template_wrapper.json

require '/demo/vendor/autoload.php';

use Twig\Environment;
use Twig\Loader\ArrayLoader;
use Twig\Source;

$twig = new Environment(new ArrayLoader([
    'base.twig' => '[{% block title %}base {{ shop }}{% endblock %}|{% block body %}{% endblock %}]',
    'mail.twig' => "{% extends 'base.twig' %}{% block title %}Order {{ number }} {{ shop }}{% endblock %}{% block extra %}{{ parent() }}{% endblock %}",
    'plain.twig' => 'no blocks {{ number }}',
    'dynamic.twig' => "{% extends layout %}{% block own %}own{% endblock %}",
]), ['strict_variables' => true]);
$twig->addGlobal('shop', 'R&D');

$context = ['number' => '<1>'];
$calls = [
    ['render', [$context]],
    ['hasBlock', ['title']],
    ['hasBlock', ['body', $context]],
    ['hasBlock', ['nope']],
    ['getBlockNames', []],
    ['renderBlock', ['title', $context]],
    ['renderBlock', ['title', ['number' => 2, 'shop' => 'other']]],
    ['renderBlock', ['title']],
    ['renderBlock', ['body']],
    ['renderBlock', ['extra']],
    ['renderBlock', ['nope', $context]],
    ['getSourceContext', []],
    ['getTemplateName', []],
    ['getDefaultEscapeStrategy', []],
];
$templateCalls = [
    ['render', [$context]],
    ['hasBlock', ['title', $context]],
    ['hasBlock', ['nope', []]],
    ['getBlockNames', [[]]],
    ['renderBlock', ['title', $context]],
    ['renderBlock', ['title', ['number' => 2, 'shop' => 'other']]],
    ['renderBlock', ['nope', $context]],
    ['getSourceContext', []],
    ['getTemplateName', []],
    ['getDefaultEscapeStrategy', []],
    ['isTraitable', []],
];
$results = [];
$record = static function (string $name, callable $load, array $calls) use (&$results): void {
    foreach ($calls as [$method, $arguments]) {
        try {
            $gives = $load()->$method(...$arguments);
            // the keys have holes where a block is in two templates
            $gives = is_array($gives) ? array_values($gives) : $gives;
            $result = ['gives' => $gives instanceof Source ? [$gives->getCode(), $gives->getName(), $gives->getPath()] : $gives];
        } catch (Throwable $e) {
            $result = ['class' => $e::class, 'message' => $e->getMessage()];
        }
        $results[] = ['template' => $name, 'method' => $method, 'arguments' => $arguments] + $result;
    }
};
foreach (['mail.twig', 'plain.twig', 'dynamic.twig'] as $name) {
    $record($name, static fn () => $twig->load($name), $calls);
}
$string = '{% block title %}string {{ number }}{% endblock %}';
$record($string, static fn () => $twig->createTemplate($string, 'of a string'), $calls);

$wrappers = $results;
$results = [];
foreach (['mail.twig', 'plain.twig', 'dynamic.twig'] as $name) {
    $record($name, static fn () => $twig->load($name)->unwrap($twig), $templateCalls);
}
$record($string, static fn () => $twig->createTemplate($string, 'of a string')->unwrap($twig), $templateCalls);
$unwrapped = $results;

$results = [];
$other = new Environment(new ArrayLoader([]));
$record('plain.twig', static fn () => $twig->load('plain.twig'), [['isOwnedBy', [$twig]], ['isOwnedBy', [$other]], ['unwrap', [$other]]]);
$owned = array_map(static fn (array $result): array => array_diff_key($result, ['template' => 0, 'method' => 0, 'arguments' => 0]), $results);

echo json_encode(['wrapper' => $wrappers, 'template' => $unwrapped, 'owned' => $owned], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
