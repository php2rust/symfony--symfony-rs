<?php
// AssetMapperDevServerSubscriber (scripts/record.sh
// asset-mapper-dev-server): the response or exception of onKernelRequest()
// for request paths, with and without a cache pool, and
// onKernelResponse()'s propagation. The assets are those the port's test
// builds; a file asset's source is /work/crates/asset-mapper/tests/Fixtures
// (the response names only the file).
//
//   php asset_mapper_dev_server.php

require '/demo/vendor/autoload.php';

use Symfony\Component\AssetMapper\AssetMapperDevServerSubscriber;
use Symfony\Component\AssetMapper\AssetMapperInterface;
use Symfony\Component\AssetMapper\MappedAsset;
use Symfony\Component\Cache\Adapter\ArrayAdapter;
use Symfony\Component\HttpFoundation\BinaryFileResponse;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\HttpKernel\Event\RequestEvent;
use Symfony\Component\HttpKernel\Event\ResponseEvent;
use Symfony\Component\HttpKernel\HttpKernelInterface;

final class ListMapper implements AssetMapperInterface
{
    public int $allAssetsCalls = 0;

    /** @param MappedAsset[] $assets */
    public function __construct(private array $assets)
    {
    }

    public function getAsset(string $logicalPath): ?MappedAsset
    {
        foreach ($this->assets as $asset) {
            if ($asset->logicalPath === $logicalPath) {
                return $asset;
            }
        }

        return null;
    }

    public function allAssets(): iterable
    {
        ++$this->allAssetsCalls;

        return $this->assets;
    }

    public function getAssetFromSourcePath(string $sourcePath): ?MappedAsset
    {
        return null;
    }

    public function getPublicPath(string $logicalPath): ?string
    {
        return $this->getAsset($logicalPath)?->publicPath;
    }
}

$kernel = new class implements HttpKernelInterface {
    public function handle(Request $request, int $type = self::MAIN_REQUEST, bool $catch = true): Response
    {
        return new Response();
    }
};

$fixtures = '/work/crates/asset-mapper/tests/Fixtures/dir1';
$assets = static fn () => [
    new MappedAsset('file1.css', $fixtures.'/file1.css', '/assets/file1.css', '/assets/file1-b3445cb7.css', "body { color: red; }\n", 'b3445cb7'),
    new MappedAsset('subdir/file5.js', $fixtures.'/file2.js', '/assets/subdir/file5.js', '/assets/subdir/file5-f4fdc37375.js', null, 'f4fdc37375'),
    new MappedAsset('missing.js', $fixtures.'/missing.js', '/assets/missing.js', '/assets/missing-0.js', null, '0'),
    new MappedAsset('voilà.css', $fixtures.'/file1.css', '/assets/voilà.css', '/assets/voilà-6344422da6.css', 'voilà', '6344422da6'),
    new MappedAsset('images/logo.unknownext', $fixtures.'/file1.css', '/assets/images/logo.unknownext', '/assets/images/logo-abc.unknownext', 'x', 'abc'),
    new MappedAsset('custom.css', $fixtures.'/file1.css', '/my-assets/custom.css', '/my-assets/custom-123.css', 'custom', '123'),
    new MappedAsset('data.foo', $fixtures.'/file1.css', '/my-assets/data.foo', '/my-assets/data-456.foo', 'foo', '456'),
];

function response_data(Response $response): array
{
    $headers = $response->headers->all();
    unset($headers['date']);
    ksort($headers);

    return [
        'class' => $response::class,
        'status' => $response->getStatusCode(),
        'headers' => $headers,
        'content' => $response instanceof BinaryFileResponse ? null : $response->getContent(),
        'file' => $response instanceof BinaryFileResponse ? basename($response->getFile()->getPathname()) : null,
    ];
}

function request(AssetMapperDevServerSubscriber $subscriber, HttpKernelInterface $kernel, string $uri, int $type = HttpKernelInterface::MAIN_REQUEST): array
{
    $event = new RequestEvent($kernel, Request::create($uri), $type);
    try {
        $subscriber->onKernelRequest($event);
    } catch (\Throwable $e) {
        return ['exception' => ['class' => $e::class, 'message' => $e->getMessage(), 'status' => method_exists($e, 'getStatusCode') ? $e->getStatusCode() : null]];
    }

    return [
        'response' => $event->hasResponse() ? response_data($event->getResponse()) : null,
        'stopped' => $event->isPropagationStopped(),
    ];
}

$out = ['requests' => []];
$subscriber = new AssetMapperDevServerSubscriber(new ListMapper($assets()));
foreach ([
    '/assets/file1-b3445cb7.css',
    '/assets/subdir/file5-f4fdc37375.js',
    '/assets/voil%C3%A0-6344422da6.css',
    '/assets/images/logo-abc.unknownext',
    '/assets/file1-b3445cb7.css?x=1',
    '/assets/file1.css',
    '/assets/missing-0.js',
    '/assets/unknown.css',
    '/assetsfile1-b3445cb7.css',
    '/other/file1-b3445cb7.css',
    '/my-assets/custom-123.css',
] as $uri) {
    $out['requests'][] = ['prefix' => null, 'uri' => $uri, 'sub' => false] + request($subscriber, $kernel, $uri);
}
$out['requests'][] = ['prefix' => null, 'uri' => '/assets/file1-b3445cb7.css', 'sub' => true] + request($subscriber, $kernel, '/assets/file1-b3445cb7.css', HttpKernelInterface::SUB_REQUEST);

$custom = new AssetMapperDevServerSubscriber(new ListMapper($assets()), '/my-assets', ['css' => 'text/x-css', 'foo' => 'application/x-foo']);
foreach (['/my-assets/custom-123.css', '/my-assets/data-456.foo', '/assets/file1-b3445cb7.css'] as $uri) {
    $out['requests'][] = ['prefix' => '/my-assets', 'uri' => $uri, 'sub' => false] + request($custom, $kernel, $uri);
}

// the cache: the first request saves the logical path, the second finds it
$mapper = new ListMapper($assets());
$cache = new ArrayAdapter();
$cached = new AssetMapperDevServerSubscriber($mapper, '/assets/', [], $cache);
$first = request($cached, $kernel, '/assets/file1-b3445cb7.css');
$afterFirst = $mapper->allAssetsCalls;
$second = request($cached, $kernel, '/assets/file1-b3445cb7.css');
$item = $cache->getItem(hash('xxh128', '/assets/file1-b3445cb7.css'));
$out['cache'] = [
    'key' => hash('xxh128', '/assets/file1-b3445cb7.css'),
    'value' => $item->get(),
    'first' => $first,
    'second' => $second,
    'all_assets_calls' => [$afterFirst, $mapper->allAssetsCalls],
];

// onKernelResponse
foreach (['with header' => ['X-Assets-Dev' => '1'], 'without header' => [], 'header 0' => ['X-Assets-Dev' => '0']] as $name => $headers) {
    $event = new ResponseEvent($kernel, Request::create('/'), HttpKernelInterface::MAIN_REQUEST, new Response('', 200, $headers));
    $subscriber->onKernelResponse($event);
    $out['response'][$name] = $event->isPropagationStopped();
}

$out['subscribed_events'] = AssetMapperDevServerSubscriber::getSubscribedEvents();

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
