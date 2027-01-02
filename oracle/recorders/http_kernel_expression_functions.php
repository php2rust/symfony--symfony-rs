<?php
// The functions that a provider class of an application gives to the
// expression language (scripts/record.sh http-kernel-expression-functions).
// crates/http-kernel/tests/expression_functions_recorded.rs makes the same
// provider and the same calls by name.
//
//   php http_kernel_expression_functions.php

require '/demo/vendor/autoload.php';

use Symfony\Component\DependencyInjection\ExpressionLanguage as ContainerExpressionLanguage;
use Symfony\Component\ExpressionLanguage\ExpressionFunction;
use Symfony\Component\ExpressionLanguage\ExpressionFunctionProviderInterface;
use Symfony\Component\ExpressionLanguage\ExpressionLanguage;
use Symfony\Component\HttpKernel\Exception\HttpExceptionInterface;
use Symfony\Component\HttpKernel\Exception\NotFoundHttpException;

final class OwnProvider implements ExpressionFunctionProviderInterface
{
    public function getFunctions(): array
    {
        return [
            new ExpressionFunction(
                'found',
                static fn (string $value): string => 'found('.$value.')',
                static function (array $variables, mixed $value): mixed {
                    return $value ?? throw new NotFoundHttpException('Nothing in '.implode(', ', array_keys($variables)).'.');
                },
            ),
            ExpressionFunction::fromPhp('strtoupper', 'upper'),
        ];
    }
}

$language = static function (string $class): ExpressionLanguage {
    $language = new $class();
    $language->registerProvider(new OwnProvider());

    return $language;
};
$calls = [
    'a_value' => [ExpressionLanguage::class, 'evaluate', 'found(a)', ['a' => 5]],
    'an_exception' => [ExpressionLanguage::class, 'evaluate', 'found(a)', ['a' => null, 'b' => 1]],
    'the_source' => [ExpressionLanguage::class, 'compile', 'found(a ~ "x")', ['a']],
    'a_php_function' => [ExpressionLanguage::class, 'evaluate', 'upper("text")', []],
    'the_source_of_a_php_function' => [ExpressionLanguage::class, 'compile', 'upper("text")', []],
    'the_language_of_the_container' => [ContainerExpressionLanguage::class, 'evaluate', 'found(a) + 1', ['a' => 5]],
    'a_function_of_the_container' => [ContainerExpressionLanguage::class, 'compile', 'parameter("x")', []],
    'an_unknown_function' => [ExpressionLanguage::class, 'evaluate', 'other(1)', []],
];
$recorded = [];
foreach ($calls as $name => [$class, $method, $expression, $variables]) {
    try {
        $result = ['gives' => $language($class)->$method($expression, $variables)];
    } catch (Exception $e) {
        $result = [
            'throws' => $e::class,
            'message' => $e->getMessage(),
            'status' => $e instanceof HttpExceptionInterface ? $e->getStatusCode() : null,
        ];
    }
    $recorded[$name] = ['class' => $class, 'method' => $method, 'expression' => $expression, 'variables' => $variables] + $result;
}

$function = (new OwnProvider())->getFunctions()[0];
$recorded['the_function'] = [
    'name' => $function->getName(),
    'compiler' => ($function->getCompiler())('1'),
    'evaluator' => ($function->getEvaluator())([], 7),
];

// `register()` and `addFunction()`, and a clone with its own functions
$double = [static fn (string $value): string => $value.'*2', static fn (array $variables, int $value): int => $value * 2];
$first = new ExpressionLanguage();
$first->register('double', ...$double);
$second = clone $first;
$second->addFunction(new ExpressionFunction('twice', ...$double));
$third = new ExpressionLanguage();
$third->evaluate('1');
$steps = [
    'a_registered_function' => static fn () => $first->evaluate('double(4)'),
    'a_function_of_the_clone' => static fn () => $second->evaluate('twice(double(4))'),
    'the_function_of_the_clone_in_the_original' => static fn () => $first->evaluate('twice(4)'),
    'a_function_after_an_evaluation' => static fn () => $third->register('double', ...$double),
    'a_function_of_the_clone_after_an_evaluation' => static fn () => (clone $third)->register('double', ...$double),
];
foreach ($steps as $name => $step) {
    try {
        $recorded['changes'][$name] = ['gives' => $step()];
    } catch (Exception $e) {
        $recorded['changes'][$name] = ['throws' => $e::class, 'message' => $e->getMessage(), 'status' => null];
    }
}
echo json_encode($recorded, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
