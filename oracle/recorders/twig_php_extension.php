<?php
// Templates that call the functions, filters and tests of an application's
// own extension class (scripts/record.sh twig-php-extension). The record has
// the output of each template or its error.
// crates/twig-bridge/tests/php_extension_recorded.rs has the same extension.
//
//   php twig_php_extension.php

require '/demo/vendor/autoload.php';

use Twig\Environment;
use Twig\Extension\AbstractExtension;
use Twig\Loader\ArrayLoader;
use Twig\RuntimeLoader\FactoryRuntimeLoader;
use Twig\TwigFilter;
use Twig\TwigFunction;
use Twig\TwigTest;

final class ShopRuntime
{
    private int $calls = 0;

    public function money(int $amount, string $currency = 'EUR', bool $short = false): string
    {
        return $amount.($short ? '' : ' ').$currency.'#'.++$this->calls;
    }
}

class Names
{
    public static function initials(string $name, string $end = '.'): string
    {
        return implode($end, array_map(static fn (string $part) => $part[0], explode(' ', $name))).$end;
    }
}

/** It has the static method of its parent. */
final class MoreNames extends Names
{
}

/** No runtime loader has it. */
final class LostRuntime
{
    public function find(): void
    {
    }
}

final class ShopExtension extends AbstractExtension
{
    public function getFunctions(): array
    {
        return [
            new TwigFunction('price', [$this, 'price'], ['needs_context' => true, 'is_safe' => ['html']]),
            new TwigFunction('total', $this->total(...), ['needs_environment' => true, 'is_variadic' => true]),
            new TwigFunction('tax_*', [$this, 'tax']),
            new TwigFunction('state', [$this, 'state'], ['needs_charset' => true, 'needs_is_sandboxed' => true]),
            new TwigFunction('sum', [$this, 'sum'], ['is_variadic' => true]),
            new TwigFunction('broken', [$this, 'broken']),
            new TwigFunction('lost', [LostRuntime::class, 'find']),
        ];
    }

    public function getFilters(): array
    {
        return [
            new TwigFilter('money', [ShopRuntime::class, 'money']),
            new TwigFilter('loud', [self::class, 'loud']),
            new TwigFilter('louder', self::class.'::loud'),
            new TwigFilter('initials', [Names::class, 'initials']),
            new TwigFilter('more_initials', MoreNames::class.'::initials'),
        ];
    }

    public function getTests(): array
    {
        return [new TwigTest('cheap', fn (int $amount, int $limit = 10): bool => $amount < $limit)];
    }

    public function price(array $context, int $amount, string $currency = 'EUR'): string
    {
        return "<b>$amount $currency</b>".($context['x'] ?? '');
    }

    public function total(Environment $twig, string $label, array $amounts = []): string
    {
        return $twig->getCharset().' '.$label.array_sum($amounts).implode(',', array_keys($amounts));
    }

    public function tax(string $country, int $amount = 1): string
    {
        return "$country:$amount";
    }

    public function state(string $charset, bool $isSandboxed, ?string $end = null): string
    {
        return $charset.var_export($isSandboxed, true).$end;
    }

    public function sum(int ...$amounts): int
    {
        return array_sum($amounts);
    }

    public function broken(): never
    {
        throw new RangeException('No price');
    }

    public static function loud(string $text, string $end = '!'): string
    {
        return strtoupper($text).$end;
    }
}

$templates = [
    'a_method_with_the_context' => '{{ price(5) }}{{ price(amount=6, currency="USD") }}',
    'a_closure_with_the_environment' => '{{ total("a") }}|{{ total("b", 1, 2) }}|{{ total("c", 1, more=5) }}',
    'a_closure_with_a_named_argument' => '{{ total(label="<d>") }}',
    'a_dynamic_name' => '{{ tax_de() }} {{ tax_fr(amount=3) }}',
    'the_charset_and_the_sandbox' => '{{ state() }}{{ state("x") }}',
    'a_php_variadic' => '{{ sum(1, 2, 3) }}{{ sum() }}',
    'a_runtime' => '{{ 5|money }} {{ 5|money(short=true) }} {{ 5|money("USD", true) }}',
    'a_static_method' => '{{ "a"|loud }}{{ "b"|loud("?") }}{{ "c"|louder(end=".") }}',
    'a_static_method_of_another_class' => '{{ "Ada Byron"|initials }}{{ "Ada Byron"|more_initials(end="-") }}',
    'a_test' => '{{ 5 is cheap ? "y" : "n" }}{{ 15 is cheap ? "y" : "n" }}{{ 15 is cheap(20) ? "y" : "n" }}{{ 1 is not cheap ? "y" : "n" }}',
    'in_an_arrow_function' => '{{ [1, 12]|filter(v => v is cheap)|map(v => v|money)|join }}',
    'an_exception' => "a\n{{ broken() }}",
    'no_runtime' => '{{ lost() }}',
    'an_unknown_argument' => '{{ price(5, colour="red") }}',
    'a_missing_argument' => '{{ price() }}',
];

$out = [];
foreach ($templates as $name => $template) {
    $twig = new Environment(new ArrayLoader(), ['cache' => false]);
    $twig->addExtension(new ShopExtension());
    $twig->addRuntimeLoader(new FactoryRuntimeLoader([ShopRuntime::class => static fn () => new ShopRuntime()]));
    try {
        $answer = ['output' => $twig->createTemplate($template, 'page')->render(['x' => '<i>'])];
    } catch (Throwable $e) {
        // the name of a template made from a string has a hash
        $answer = ['class' => $e::class, 'message' => preg_replace('/ \(string template \w+\)/', '', $e->getMessage()), 'previous' => null === $e->getPrevious() ? null : $e->getPrevious()::class];
    }
    $out[] = ['name' => $name, 'template' => $template] + $answer;
}
echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
