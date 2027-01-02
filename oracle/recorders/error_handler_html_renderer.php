<?php
// symfony/error-handler's HtmlErrorRenderer pages and FileLinkFormatter
// links, as vectors for crates/error-handler/tests/data/html_renderer.json
// (scripts/record.sh error-handler-html-renderer).
//
// Each case is a FlattenException built from a spec (class, message,
// code, status code, file, line, trace frames, previous exceptions) and
// rendered by HtmlErrorRenderer's private renderException() (the page
// that render() sets as the exception's string) with debug on and off,
// and (for the second case) by getBody(). The files named do not exist, but
// for "%SOURCE%": a file with the case's "source", which stands for its
// path in the pages. The spec is written out with the pages, so the Rust
// test builds the same exceptions. "nonces" are setNonce()'s arguments.
//
// A value in a frame's args can be {"object": class} (an instance of
// that class), {"incomplete": class} (an unserialized object of an
// unknown class) or {"hex": bytes} (a binary string); "message_hex" is a
// message given as bytes.

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/error-handler');

use Symfony\Component\ErrorHandler\ErrorRenderer\FileLinkFormatter;
use Symfony\Component\ErrorHandler\ErrorRenderer\HtmlErrorRenderer;
use Symfony\Component\ErrorHandler\Exception\FlattenException;

unset($_ENV['SYMFONY_IDE'], $_SERVER['SYMFONY_IDE']);

$vendorFrames = [
    ['file' => '/app/vendor/symfony/http-kernel/HttpKernel.php', 'line' => 183, 'function' => 'handleRaw', 'class' => 'Symfony\Component\HttpKernel\HttpKernel', 'type' => '->', 'args' => [['object' => 'ArrayObject'], 1]],
    ['file' => '/app/vendor/symfony/http-kernel/Kernel.php', 'line' => 197, 'function' => 'handle', 'class' => 'Symfony\Component\HttpKernel\HttpKernel', 'type' => '->', 'args' => [['object' => 'ArrayObject'], 1, true]],
    ['file' => '/app/public/index.php', 'line' => 20, 'function' => 'handle', 'class' => 'Symfony\Component\HttpKernel\Kernel', 'type' => '->', 'args' => [['object' => 'ArrayObject']]],
];

$cases = [
    'runtime exception' => [
        'class' => 'RuntimeException',
        'message' => 'Foo',
        'code' => 0,
        'status_code' => 500,
        'file' => '/app/src/Kernel.php',
        'line' => 10,
        'trace' => [],
        'renderer' => [],
    ],
    'not found with previous' => [
        'class' => 'Symfony\Component\HttpKernel\Exception\NotFoundHttpException',
        'message' => 'No route found for "GET http://localhost/missing"',
        'code' => 0,
        'status_code' => 404,
        'file' => '/app/vendor/symfony/http-kernel/EventListener/RouterListener.php',
        'line' => 156,
        'trace' => array_merge([
            ['file' => '/app/vendor/symfony/event-dispatcher/Debug/WrappedListener.php', 'line' => 115, 'function' => 'onKernelRequest', 'class' => 'Symfony\Component\HttpKernel\EventListener\RouterListener', 'type' => '->', 'args' => [['object' => 'ArrayObject'], 'kernel.request', ['object' => 'stdClass']]],
            ['file' => '/app/var/cache/dev/ContainerAbc/App_KernelDevDebugContainer.php', 'line' => 12, 'function' => '{closure}', 'args' => []],
        ], $vendorFrames),
        'previous' => [
            [
                'class' => 'Symfony\Component\Routing\Exception\ResourceNotFoundException',
                'message' => 'No routes found for "/missing/".',
                'code' => 0,
                'status_code' => 500,
                'file' => '/app/vendor/symfony/routing/Matcher/Dumper/CompiledUrlMatcherTrait.php',
                'line' => 70,
                'trace' => [
                    ['file' => '/app/vendor/symfony/routing/Matcher/UrlMatcher.php', 'line' => 87, 'function' => 'match', 'class' => 'Symfony\Component\Routing\Matcher\CompiledUrlMatcher', 'type' => '->', 'args' => ['/missing']],
                ],
            ],
        ],
        'renderer' => ['file_link_format' => 'vscode', 'project_dir' => '/app'],
    ],
    'user code and arguments' => [
        'class' => 'App\Exception\BrokenException',
        'message' => "Something <b>broke</b> & \"failed\" in 'x'.\nSecond line: él",
        'code' => 42,
        'status_code' => 503,
        'file' => '/app/src/Controller/HomeController.php',
        'line' => 25,
        'trace' => array_merge([
            ['file' => '/app/src/Controller/HomeController.php', 'line' => 18, 'function' => 'broken', 'class' => 'App\Controller\HomeController', 'type' => '->', 'args' => [
                'foo123', 1, null, 1.5, -0.1, false, true, ['hex' => '89504e470d0a1a0a00'], "it's \\ \"quoted\"\nline", ['a' => 1, 'b' => [2, ['c' => 'd']]], [], ['incomplete' => 'App\Gone'], ['object' => 'DateTimeImmutable'],
            ]],
            ['function' => 'call_user_func_array', 'args' => [['object' => 'Closure'], []]],
            ['file' => '/app/src/Service/Helper.php', 'line' => 0, 'function' => 'help', 'class' => 'Helper', 'type' => '::'],
            ['file' => '/app/src/run.php', 'line' => 3],
        ], $vendorFrames),
        'renderer' => ['project_dir' => '/app', 'output_buffer' => 'Some <b>output</b> before the error'],
    ],
    'messages that name files' => [
        'class' => 'ErrorException',
        'message' => 'Warning: include(): Failed opening "/app/config/missing.php" at line 12; in /app/src/a.php line 3; in "/srv/b.php" on line 7; in "/app/src/c.php" line 5',
        'code' => 0,
        'status_code' => 500,
        'file' => '/app/src/a.php',
        'line' => 3,
        'trace' => [],
        'renderer' => ['project_dir' => '/app', 'file_link_format' => 'phpstorm://open?file=%f&line=%l&/app/>/home/me/app/'],
    ],
    'empty message and long message chain' => [
        'class' => 'LogicException',
        'message' => '',
        'code' => 0,
        'status_code' => 500,
        'file' => '/app/src/x.php',
        'line' => 1,
        'trace' => [['file' => '/app/src/y.php', 'line' => 2, 'function' => 'x', 'args' => [str_repeat('long ', 50)]]],
        'previous' => [
            [
                'class' => 'Exception',
                'message' => str_repeat('A very long message. ', 10),
                'code' => 7,
                'status_code' => 500,
                'file' => '/app/src/z.php',
                'line' => 9,
                'trace' => [],
            ],
            [
                'class' => 'TypeError',
                'message' => 'Argument #1 ($x) must be of type int, string given',
                'code' => 0,
                'status_code' => 500,
                'file' => '/app/vendor/lib/w.php',
                'line' => 4,
                'trace' => [['file' => '/app/vendor/lib/v.php', 'line' => 5, 'function' => 'w', 'args' => ['12']]],
            ],
        ],
        'renderer' => ['charset' => 'utf-8'],
    ],
    'teapot and invalid UTF-8' => [
        'class' => 'Exception',
        'message_hex' => bin2hex("Bad \xff\xfe bytes <x>"),
        'code' => 0,
        'status_code' => 418,
        'file' => '/app/src/t.php',
        'line' => 1,
        'trace' => [],
        'renderer' => [],
    ],
    'source code' => [
        'class' => 'App\Exception\BrokenException',
        'message' => 'Failed in %SOURCE% line 12',
        'code' => 0,
        'status_code' => 500,
        'file' => '%SOURCE%',
        'line' => 12,
        'trace' => [
            ['file' => '%SOURCE%', 'line' => 1, 'function' => 'first', 'args' => []],
            ['file' => '%SOURCE%', 'line' => 24, 'function' => 'last', 'args' => []],
            ['file' => '%SOURCE%', 'line' => 90, 'function' => 'outside', 'args' => []],
        ],
        'source' => <<<'SOURCE'
            <!DOCTYPE html>
            <?php
            namespace App;

            /**
             * A <b>comment</b> of & many
             * lines.
             */
            #[Attribute]
            final class Example
            {
                    public function run(string $name, int ...$numbers): ?string
                    {
                        // One line.
            	        $text = "Hello $name, {$numbers[0]} <&>";
                        $heredoc = <<<TEXT
                            Dear $name,
                              $numbers[1]
                            TEXT;

                        return 'a \'b\''.$text.$heredoc.1.5; # end
                    }
            }
            ?>
            <p>After</p>
            SOURCE,
        'renderer' => ['file_link_format' => 'vscode', 'nonces' => ['s"1', 't&2']],
    ],
    'four exceptions' => [
        'class' => 'App\One',
        'message' => 'One',
        'code' => 0,
        'status_code' => 500,
        'file' => '/app/vendor/a/b.php',
        'line' => 3,
        'trace' => [],
        'previous' => array_map(fn ($name) => [
            'class' => 'App\\'.$name,
            'message' => 'Four' === $name ? str_repeat('Long ', 40) : ('Three' === $name ? '' : $name),
            'code' => 0,
            'status_code' => 500,
            'file' => '/app/vendor/a/b.php',
            'line' => 3,
            'trace' => [],
        ], ['Two', 'Three', 'Four', 'Five']),
        'renderer' => ['project_dir' => '/app', 'nonces' => ['both', null]],
    ],
    'trace with more than 1000 frames' => [
        'class' => 'Error',
        'message' => 'Maximum call stack',
        'code' => 0,
        'status_code' => 500,
        'file' => '/app/src/Loop.php',
        'line' => 3,
        'trace' => array_map(fn ($i) => ['file' => 0 === $i % 50 ? '/app/vendor/lib/v.php' : '/app/src/Loop.php', 'line' => 1 + $i, 'function' => 'loop', 'class' => 'App\Loop', 'type' => '->'], range(0, 1004)),
        'renderer' => ['project_dir' => '/app'],
    ],
    'unknown status code' => [
        'class' => 'Exception',
        'message' => 'Odd',
        'code' => 0,
        'status_code' => 599,
        'file' => '',
        'line' => 0,
        'trace' => [],
        'renderer' => [],
    ],
];

function arg_value(mixed $value): mixed
{
    if (is_array($value) && 1 === count($value)) {
        if (isset($value['object'])) {
            return match ($value['object']) {
                'Closure' => static fn () => null,
                'DateTimeImmutable' => new DateTimeImmutable('@0'),
                default => new $value['object'](),
            };
        }
        if (isset($value['incomplete'])) {
            return unserialize(sprintf('O:%d:"%s":0:{}', strlen($value['incomplete']), $value['incomplete']));
        }
        if (isset($value['hex'])) {
            return hex2bin($value['hex']);
        }
    }

    return is_array($value) ? array_map(arg_value(...), $value) : $value;
}

function flatten(array $spec): FlattenException
{
    $e = FlattenException::createFromThrowable(new Exception(), $spec['status_code']);
    $e->setClass($spec['class']);
    $e->setMessage(isset($spec['message_hex']) ? hex2bin($spec['message_hex']) : $spec['message']);
    $e->setCode($spec['code']);
    $e->setFile($spec['file']);
    $e->setLine($spec['line']);
    $trace = [];
    foreach ($spec['trace'] as $frame) {
        if (isset($frame['args'])) {
            $frame['args'] = array_map(arg_value(...), $frame['args']);
        }
        $trace[] = $frame;
    }
    $e->setTrace($trace, $spec['file'], $spec['line']);
    $previous = null;
    foreach (array_reverse($spec['previous'] ?? []) as $p) {
        $flat = flatten($p);
        $flat->setPrevious($previous);
        $previous = $flat;
    }
    $e->setPrevious($previous);

    return $e;
}

function renderer(array $options, bool $debug): HtmlErrorRenderer
{
    $renderer = new HtmlErrorRenderer(
        $debug,
        $options['charset'] ?? null,
        $options['file_link_format'] ?? null,
        $options['project_dir'] ?? null,
        $options['output_buffer'] ?? '',
    );
    if (isset($options['nonces'])) {
        $renderer->setNonce(...$options['nonces']);
    }

    return $renderer;
}

$renderException = new ReflectionMethod(HtmlErrorRenderer::class, 'renderException');

$out = ['cases' => [], 'stylesheet' => [], 'file_links' => []];
foreach ($cases as $name => $spec) {
    if (isset($spec['source'])) {
        file_put_contents($source = '/tmp/symfony-rs-source.php', $spec['source']);
        $e = flatten(json_decode(str_replace('%SOURCE%', $source, json_encode($spec, JSON_UNESCAPED_SLASHES)), true));
    } else {
        $source = null;
        $e = flatten($spec);
    }
    $pages = [];
    foreach ([false, true] as $debug) {
        $pages[$debug ? 'debug' : 'non_debug'] = $renderException->invoke(renderer($spec['renderer'], $debug), $e);
        if (null !== $source) {
            $pages[$debug ? 'debug' : 'non_debug'] = str_replace($source, '%SOURCE%', $pages[$debug ? 'debug' : 'non_debug']);
        }
    }
    $out['cases'][] = [
        'name' => $name,
        'spec' => $spec,
        'status_text' => $e->getStatusText(),
        'non_debug' => $pages['non_debug'],
        'debug' => $pages['debug'],
        'body' => 'not found with previous' === $name ? renderer($spec['renderer'], true)->getBody($e) : null,
    ];
}

$out['stylesheet'] = [
    'non_debug' => renderer([], false)->getStylesheet(),
    'debug' => renderer([], true)->getStylesheet(),
];
$out['javascript'] = renderer([], true)->getJavaScript();

// dumpExceptionProperties(): a table of var-dumper dumps, with the random
// ids of the dumps as "sf-dump-N".
class PropertiesException extends RuntimeException
{
    public array $details = ['nested' => ['value', 1, null, 1.5, true]];
    protected ?string $hidden = "two\nlines <b>";
    private int $count = 42;
}
$renderer = renderer(['nonces' => ['script"', 'style&']], true);
$page = $renderer->render(new PropertiesException('Foo'))->getAsString();
$start = strpos($page, '<details class="exception-properties-wrapper"');
$out['properties'] = preg_replace('/sf-dump-\d+/', 'sf-dump-N', substr($page, $start, strpos($page, '</details>', $start) - $start));
foreach ([
    ['format' => null, 'file' => '/app/src/a.php', 'line' => 3],
    ['format' => 'vscode', 'file' => '/app/src/a.php', 'line' => 3],
    ['format' => 'textmate', 'file' => '/app/src/a b.php', 'line' => 0],
    ['format' => 'phpstorm://open?file=%f&line=%l', 'file' => '/app/src/a.php', 'line' => 12],
    ['format' => 'vscode://file/%f:%l&/var/www/app/>/user/name/project/&/var/www/app2/>/user/name/project2/', 'file' => '/var/www/app2/file.php', 'line' => 3],
    ['format' => 'editor://%f&/x/>/y/', 'file' => '/z/x/file.php', 'line' => 3],
    ['format' => 'unknown-ide', 'file' => '/app/a.php', 'line' => 1],
    ['format' => '', 'file' => '/app/a.php', 'line' => 1],
] as $case) {
    $case['link'] = (new FileLinkFormatter($case['format']))->format($case['file'], $case['line']);
    $out['file_links'][] = $case;
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
