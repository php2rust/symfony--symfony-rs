<?php
// CompiledUrlMatcherDumper::getCompiledRoutes() and CompiledUrlMatcher
// answers for crates/routing/tests/data/compiled_url_matcher.json
// (scripts/record.sh routing-compiled-url-matcher). First the 15
// collections of CompiledUrlMatcherDumperTest::getRouteCollections()
// (whose testDump compares dump(), the PHP file, which is not ported),
// then 1,000 collections generated as routing_url_matcher.php generates
// them. For each: the routes, the compiled routes (["ok", typed array,
// whether $checkCondition is a closure] or ["throws", class, base64
// message]), and requests in generated contexts, each matched by
// CompiledUrlMatcher and by a subclass implementing
// RedirectableUrlMatcherInterface whose redirect() returns
// ['_redirect' => [$path, $route, $scheme]].
//
// A route entry is [name, path, defaults, requirements, options, host,
// schemes, methods, priority, condition]; strings are base64, values typed
// (lib/typed.php). A result is ["ok", typed attributes] or ["throws",
// class, base64 message, base64 allowed methods].

namespace PHPUnit\Framework {
    // The test class is loaded for its data provider only.
    abstract class TestCase
    {
    }
}

namespace {

error_reporting(E_ALL);
ini_set('memory_limit', '1G');

require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/typed.php';
upstream_install('symfony/routing');
require '/work/upstream/symfony/routing/Tests/Matcher/Dumper/CompiledUrlMatcherDumperTest.php';

use Symfony\Component\Routing\Exception\MethodNotAllowedException;
use Symfony\Component\Routing\Matcher\CompiledUrlMatcher;
use Symfony\Component\Routing\Matcher\Dumper\CompiledUrlMatcherDumper;
use Symfony\Component\Routing\Matcher\RedirectableUrlMatcherInterface;
use Symfony\Component\Routing\RequestContext;
use Symfony\Component\Routing\Route;
use Symfony\Component\Routing\RouteCollection;
use Symfony\Component\Routing\Tests\Matcher\Dumper\CompiledUrlMatcherDumperTest;

mt_srand(20261210);

set_error_handler(static fn () => true);

final class Redirecting extends CompiledUrlMatcher implements RedirectableUrlMatcherInterface
{
    public function redirect(string $path, string $route, ?string $scheme = null): array
    {
        return ['_redirect' => [$path, $route, $scheme]];
    }
}

function pick(array $items): mixed
{
    return $items[mt_rand(0, \count($items) - 1)];
}

function chance(int $percent): bool
{
    return mt_rand(1, 100) <= $percent;
}

const WORDS = ['foo', 'bar', 'a', 'blog', 'x.y', 'admin', 'api', 'p'];
const UTF8_WORDS = ['é', 'bär', 'è'];
const REQUIREMENTS = ['\d+', '[a-z]+', '.+', '.*', 'foo|bar', '(a|b)', '[^/]+', '\w+', 'en|fr', '[^.]+', '/(?!/)'];
const VALUES = ['1', '123', 'abc', 'foo', 'bar', 'x.y', 'a/b', '%2F', 'é', '%C3%A9', '', 'foo%23', 'EN', 'en', '0', 'a-b', '%FF', ' ', '%0A', 'foo/'];

/** A random path pattern and the variable names it uses. */
function path_pattern(bool $utf8): array
{
    if (chance(8)) {
        return ['/', []];
    }
    $segments = [];
    $vars = [];
    $n = mt_rand(1, 4);
    for ($i = 0; $i < $n; ++$i) {
        $name = 'v'.\count($vars);
        switch (mt_rand(0, 9)) {
            case 0:
            case 1:
            case 2:
                $segments[] = $utf8 && chance(30) ? pick(UTF8_WORDS) : pick(WORDS);
                break;
            case 3:
                $segments[] = '{'.$name.'<'.pick(REQUIREMENTS).'>}';
                $vars[] = $name;
                break;
            case 4:
                $segments[] = '{'.$name.'?'.pick(['x', '', 'd1', 'null']).'}';
                $vars[] = $name;
                break;
            case 5:
                $segments[] = '{!'.$name.'}';
                $vars[] = $name;
                break;
            case 6:
                $segments[] = '{'.$name.':entity'.(chance(50) ? '.slug' : '').'}';
                $vars[] = $name;
                break;
            case 7:
                $b = 'v'.(\count($vars) + 1);
                $segments[] = '{'.$name.'}'.pick(['.', '-', '']).'{'.$b.'}';
                $vars[] = $name;
                $vars[] = $b;
                break;
            default:
                $segments[] = pick(WORDS).'{'.$name.'}';
                $vars[] = $name;
        }
    }
    if (chance(15)) {
        $segments[] = '{_format}';
        $vars[] = '_format';
    }

    return ['/'.implode('/', $segments).(chance(25) ? '/' : ''), $vars];
}

/** A random route entry. */
function route_entry(int $index): array
{
    $utf8 = chance(15);
    [$path, $vars] = path_pattern($utf8);
    $defaults = [];
    $requirements = [];
    foreach ($vars as $var) {
        if (chance(30)) {
            $defaults[$var] = pick(['x', 'aaa', '', '0', null, 'default']);
        }
        if (chance(25)) {
            $requirements[$var] = pick(REQUIREMENTS);
        }
    }
    if (chance(5)) {
        $defaults['_canonical_route'] = pick(['canonical', null, 'r0']);
    }
    if (chance(10)) {
        $defaults['_controller'] = 'App\\Controller::'.pick(WORDS);
    }
    $host = '';
    if (chance(20)) {
        $host = pick(['example.com', '{sub}.example.com', '{h}', 'app.{domain}', 'EN.example.com']);
        if (str_contains($host, '{domain}') && chance(50)) {
            $requirements['domain'] = pick(['.+', '[a-z]+', '(?<name>.+)']);
        }
        if (str_contains($host, '{sub}') && chance(50)) {
            $requirements['sub'] = pick(['en|fr', 'EN|FR']);
        }
    }
    $schemes = chance(20) ? pick([['https'], ['http'], ['https', 'http'], ['FTP', 'HTTPS']]) : [];
    $methods = chance(35) ? pick([['GET'], ['POST'], ['PUT', 'DELETE'], ['get', 'head'], ['HEAD'], ['GET', 'OPTIONS'], ['post']]) : [];
    $options = $utf8 ? ['utf8' => true] : (chance(5) ? ['utf8' => false] : []);

    return ['r'.$index.(chance(5) ? '$é|' : ''), $path, $defaults, $requirements, $options, $host, $schemes, $methods, chance(15) ? mt_rand(-1, 2) : 0];
}

/** A request path derived from a route path, or another one. */
function request_path(array $entries): string
{
    if (chance(10)) {
        return pick(['/', '', '0', '//', '/nothing/here', '/foo%0a', '/%2F', '/a//b']);
    }
    $path = pick($entries)[1];
    $path = preg_replace_callback('#\{!?([\w\x80-\xFF]+)(?::[\w.]+)?(?:<[^>]*>)?(?:\?[^}]*)?\}#', static fn () => pick(VALUES), $path);
    if (chance(20)) {
        $path = str_ends_with($path, '/') ? rtrim($path, '/') : $path.'/';
    }
    if (chance(5)) {
        $path = strtoupper($path);
    }
    if (chance(10)) {
        $path = rawurlencode($path);
        $path = str_replace('%2F', '/', $path);
    }

    return $path;
}

function outcome(callable $f): array
{
    try {
        return ['ok', typed_value($f())];
    } catch (\Throwable $e) {
        $allowed = $e instanceof MethodNotAllowedException ? array_map('base64_encode', array_values($e->getAllowedMethods())) : [];

        return ['throws', $e::class, base64_encode($e->getMessage()), $allowed];
    }
}


function encode_routes(RouteCollection $collection): array
{
    $entries = [];
    foreach ($collection->all() as $name => $route) {
        $entries[] = [
            base64_encode($name), base64_encode($route->getPath()), typed_value($route->getDefaults()), typed_value($route->getRequirements()),
            typed_value(array_diff_key($route->getOptions(), ['compiler_class' => 1])), base64_encode($route->getHost()),
            array_map('base64_encode', $route->getSchemes()), array_map('base64_encode', $route->getMethods()),
            $collection->getPriority($name) ?? 0, base64_encode($route->getCondition()),
        ];
    }

    return $entries;
}

function compiled(RouteCollection $collection): array
{
    try {
        $compiled = (new CompiledUrlMatcherDumper(clone_collection($collection)))->getCompiledRoutes();
    } catch (\Throwable $e) {
        return [['throws', $e::class, base64_encode($e->getMessage())], null];
    }
    $closure = $compiled[4] instanceof \Closure;
    $data = $compiled;
    $data[4] = null;

    return [['ok', typed_value($data), $closure], $compiled];
}

function case_of(RouteCollection $collection, array $paths): array
{
    [$entry, $compiled] = compiled($collection);
    $requests = [];
    foreach ($paths as $path) {
        $method = pick(['GET', 'GET', 'HEAD', 'POST', 'PUT', 'OPTIONS']);
        $scheme = pick(['http', 'http', 'https']);
        $host = pick(['localhost', 'example.com', 'en.example.com', 'foo', 'app.example.com', 'app', 'www.example.com', 'en.example.net']);
        $baseUrl = chance(10) ? '/sub/front.php' : '';
        $context = new RequestContext($baseUrl, $method, $host, $scheme);
        $requests[] = [
            base64_encode($path), $method, $host, $scheme, base64_encode($baseUrl),
            null === $compiled ? null : outcome(static fn () => (new CompiledUrlMatcher($compiled, clone $context))->match($path)),
            null === $compiled ? null : outcome(static fn () => (new Redirecting($compiled, clone $context))->match($path)),
        ];
    }

    return [encode_routes($collection), $entry, $requests];
}

/** A copy whose routes are not compiled yet. */
function clone_collection(RouteCollection $collection): RouteCollection
{
    $copy = new RouteCollection();
    foreach ($collection->all() as $name => $route) {
        $copy->add($name, clone $route, $collection->getPriority($name) ?? 0);
    }

    return $copy;
}

$cases = [];
foreach (CompiledUrlMatcherDumperTest::getRouteCollections() as [$collection, $fixture]) {
    $entries = array_map(static fn (Route $r) => [null, $r->getPath()], $collection->all());
    $paths = [];
    for ($r = 0; $r < 40; ++$r) {
        $paths[] = $entries ? request_path(array_values($entries)) : '/';
    }
    $cases[] = [$fixture, ...case_of($collection, $paths)];
}

for ($c = 0; $c < 1000; ++$c) {
    $collection = new RouteCollection();
    $entries = [];
    $count = mt_rand(1, 8);
    for ($i = 0; $i < $count; ++$i) {
        $entry = route_entry($i);
        try {
            $route = new Route($entry[1], $entry[2], $entry[3], $entry[4], $entry[5], $entry[6], $entry[7]);
        } catch (\Throwable) {
            continue;
        }
        $collection->add($entry[0], $route, $entry[8]);
        $entries[] = $entry;
    }
    if (!$entries) {
        continue;
    }
    $paths = [];
    for ($r = 0; $r < 5; ++$r) {
        $paths[] = request_path($entries);
    }
    $cases[] = [null, ...case_of($collection, $paths)];
}

echo json_encode($cases, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES), "\n";
}
