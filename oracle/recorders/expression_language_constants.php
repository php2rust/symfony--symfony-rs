<?php
// symfony/expression-language ConstantFunctionProvider vectors
// (scripts/record.sh expression-language-constants) for
// crates/expression-language/tests/data/constants.json:
//
//   calls     [allowed constants, function, constant name, compiled
//             source of `function(name)`, its outcome, compiled source of
//             the call with a string literal, its outcome]
//   literals  [allowed constants, expression, compiled source, outcome]
//
// An outcome is ["returns", value] (an enum case as ["case", class,
// name]) or ["throws", class, message].
//
// The recorder loads the pinned sources from upstream/ (scripts/
// fetch-upstream.sh), so it also runs in the plain PHP image.

use Symfony\Component\ExpressionLanguage\ConstantFunctionProvider;
use Symfony\Component\ExpressionLanguage\ExpressionFunctionProviderInterface;
use Symfony\Component\ExpressionLanguage\Compiler;
use Symfony\Component\ExpressionLanguage\Lexer;
use Symfony\Component\ExpressionLanguage\Parser;
use Symfony\Component\ExpressionLanguage\Tests\Fixtures\FooBackedEnum;
use Symfony\Component\ExpressionLanguage\Tests\Fixtures\FooConstants;
use Symfony\Component\ExpressionLanguage\Tests\Fixtures\FooEnum;

$source = dirname(__DIR__, 2).'/upstream/symfony/expression-language';
spl_autoload_register(static function (string $class) use ($source): void {
    $prefix = 'Symfony\\Component\\ExpressionLanguage\\';
    if (str_starts_with($class, $prefix) && is_file($file = $source.'/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php')) {
        require_once $file;
    }
}, true, true);

spl_autoload_register(static function (string $class): void {
    if ('Symfony\\Contracts\\Service\\ResetInterface' === $class) {
        require_once dirname(__DIR__, 2).'/upstream/symfony/service-contracts/ResetInterface.php';
    }
});

function outcome(callable $call): array
{
    try {
        $value = $call();
    } catch (\Throwable $e) {
        return ['throws', $e::class, $e->getMessage()];
    }

    return ['returns', $value instanceof \UnitEnum ? ['case', $value::class, $value->name] : $value];
}

function compile(array $allowed, string $expression, array $names): string
{
    $functions = [];
    foreach ((new ConstantFunctionProvider($allowed))->getFunctions() as $function) {
        $functions[$function->getName()] = ['compiler' => $function->getCompiler(), 'evaluator' => $function->getEvaluator()];
    }
    $nodes = (new Parser($functions))->parse((new Lexer())->tokenize($expression), $names);

    return (new Compiler($functions))->compile($nodes)->getSource();
}

$namespace = 'Symfony\Component\ExpressionLanguage\Tests';
$calls = [
    // provideAllowedConstants()
    [[FooConstants::class.'::ROLE_ADMIN'], 'constant', FooConstants::class.'::ROLE_ADMIN'],
    [[FooConstants::class.'::ROLE_*'], 'constant', FooConstants::class.'::ROLE_ADMIN'],
    [[FooConstants::class.'::*'], 'constant', FooConstants::class.'::SECRET'],
    [[$namespace.'\*::*'], 'constant', FooConstants::class.'::SECRET'],
    [[FooConstants::class.'::ROLE_ADMIN'], 'constant', '\\'.FooConstants::class.'::ROLE_ADMIN'],
    [['\\'.FooConstants::class.'::ROLE_ADMIN'], 'constant', FooConstants::class.'::ROLE_ADMIN'],
    [['PHP_VERSION'], 'constant', 'PHP_VERSION'],
    [['PHP_*'], 'constant', 'PHP_EOL'],
    [['E_ALL', FooConstants::class.'::SECRET'], 'constant', FooConstants::class.'::SECRET'],
    [[FooEnum::class.'::*'], 'constant', FooEnum::class.'::Foo'],
    // provideDeniedConstants()
    [[], 'constant', 'PHP_VERSION'],
    [['PHP_*'], 'constant', 'E_ALL'],
    [[FooConstants::class.'::ROLE_*'], 'constant', FooConstants::class.'::SECRET'],
    [[FooConstants::class.'::*'], 'constant', FooConstants::class.'X::SECRET'],
    [[FooConstants::class.'::*'], 'constant', strtolower(FooConstants::class).'::SECRET'],
    [[$namespace.'\Fixtures\*'], 'constant', FooConstants::class.'::SECRET'],
    [['PHP_VERSION'], 'constant', 'Foo\PHP_VERSION'],
    [['PHP_VERSION'], 'constant', "PHP_VERSION\n"],
    [['PHP_VERSION'], 'constant', '\\\\PHP_VERSION'],
    [['*::*'], 'constant', 'self::SECRET'],
    [['*::*'], 'constant', 'static::SECRET'],
    [['*::*'], 'constant', 'parent::SECRET'],
    [['*::*'], 'constant', '\self::SECRET'],
    [['*::*'], 'constant', 'SELF::SECRET'],
    // the enum tests
    [[$namespace.'\Fixtures\Foo*Enum::*'], 'enum', FooBackedEnum::class.'::Bar'],
    [[FooEnum::class.'::*'], 'enum', FooBackedEnum::class.'::Bar'],
    [[FooConstants::class.'::*'], 'enum', FooConstants::class.'::SECRET'],
];

$out = ['php' => \PHP_VERSION, 'calls' => [], 'literals' => []];
foreach ($calls as [$allowed, $function, $constant]) {
    $variable = compile($allowed, $function.'(name)', ['name']);
    $literal = compile($allowed, sprintf('%s("%s")', $function, addcslashes($constant, "\\\"\n")), []);
    $out['calls'][] = [
        $allowed, $function, $constant,
        $variable, outcome(static function () use ($variable, $constant) { $name = $constant; return eval('return '.$variable.';'); }),
        $literal, outcome(static fn () => eval('return '.$literal.';')),
    ];
}

$fixtures = [FooConstants::class.'::*', FooEnum::class.'::*'];
$values = ['name' => FooConstants::class.'::SECRET', 'enumName' => FooEnum::class.'::Foo', 'v' => '!'];
foreach ([
    // testLiteralNamesAreCheckedWhenCompiling()
    [['PHP_VERSION'], 'constant("PHP_VERSION")'],
    [['PHP_VERSION'], 'enum("PHP_VERSION")'],
    [['PHP_VERSION'], 'constant("E_ALL")'],
    [['PHP_VERSION'], 'enum("E_ALL")'],
    [['PHP_VERSION'], 'true or constant("E_ALL")'],
    // testCompiledCodeDoesNotOverwriteVariables()
    [$fixtures, 'constant(name) ~ v'],
    [$fixtures, 'enum(enumName).name ~ v'],
    [$fixtures, sprintf('enum("%s").name ~ v', addcslashes(FooEnum::class.'::Foo', '\\'))],
] as [$allowed, $expression]) {
    $compiled = compile($allowed, $expression, array_keys($values));
    $out['literals'][] = [$allowed, $expression, $compiled, outcome(static function () use ($compiled, $values) { extract($values); return eval('return '.$compiled.';'); })];
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
