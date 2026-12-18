<?php
// symfony/expression-language SerializedParsedExpression vectors
// (scripts/record.sh expression-language-serialized) for
// crates/expression-language/tests/data/serialized.json:
//
//   cases    [expression, names, serialize($nodes) in base64,
//            (string) getNodes(), getNodes()->dump()] for nodes that
//            Parser::parse() gives.
//   invalid  [serialized form in base64, getNodes() exception class,
//            message] for forms that do not unserialize to a Node.
//
// The recorder loads the pinned sources from upstream/ (scripts/
// fetch-upstream.sh), so it also runs in the plain PHP image.

use Symfony\Component\ExpressionLanguage\Lexer;
use Symfony\Component\ExpressionLanguage\Parser;
use Symfony\Component\ExpressionLanguage\SerializedParsedExpression;

$source = dirname(__DIR__, 2).'/upstream/symfony/expression-language';
spl_autoload_register(static function (string $class) use ($source): void {
    $prefix = 'Symfony\\Component\\ExpressionLanguage\\';
    if (str_starts_with($class, $prefix) && is_file($file = $source.'/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php')) {
        require_once $file;
    }
}, true, true);

$parser = new Parser(['constant' => true, 'max' => true]);
$lexer = new Lexer();

$expressions = [
    ['25', []],
    ['"text"', []],
    ['null', []],
    ['true', []],
    ['1.5e3', []],
    ['foo', ['foo']],
    ['foo ?? "none"', ['foo']],
    ['-foo', ['foo']],
    ['not foo', ['foo']],
    ['1 + 2 * 3', []],
    ['a ~ "x" ~ b', ['a', 'b']],
    ['a in [1, 2]', ['a']],
    ['a matches "/^x/"', ['a']],
    ['a ? b : c', ['a', 'b', 'c']],
    ['a ?: b', ['a', 'b']],
    ['[1, 2, [3]]', []],
    ['{a: 1, "b": 2, 3: c}', ['c']],
    ['constant("PHP_VERSION")', []],
    ['max(1, a, 3)', ['a']],
    ['foo.bar', ['foo']],
    ['foo?.bar', ['foo']],
    ['foo.bar(1, 2)', ['foo']],
    ['foo?.bar()', ['foo']],
    ['foo["bar"]', ['foo']],
    ['foo?.["bar"]', ['foo']],
    ['foo.bar.baz ?? 0', ['foo']],
    ['a..b', ['a', 'b']],
    ['a << 2 | b', ['a', 'b']],
];

$cases = [];
foreach ($expressions as [$expression, $names]) {
    $nodes = $parser->parse($lexer->tokenize($expression), $names);
    $serialized = serialize($nodes);
    $parsed = new SerializedParsedExpression($expression, $serialized);
    $cases[] = [$expression, $names, base64_encode($serialized), (string) $parsed->getNodes(), $parsed->getNodes()->dump()];
}

$invalid = [];
foreach (['', 'x', 'i:5;', 'O:8:"stdClass":0:{}', 'a:0:{}'] as $serialized) {
    $parsed = new SerializedParsedExpression('1', $serialized);
    try {
        @$parsed->getNodes();
        $invalid[] = [base64_encode($serialized), null, null];
    } catch (\Throwable $e) {
        $invalid[] = [base64_encode($serialized), $e::class, $e->getMessage()];
    }
}

echo json_encode(['php' => PHP_VERSION, 'cases' => $cases, 'invalid' => $invalid], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE), "\n";
