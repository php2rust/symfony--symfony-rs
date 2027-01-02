<?php
// A subclass of Symfony\Component\HttpKernel\HttpCache\HttpCache that
// overrides its methods (scripts/record.sh http-kernel-http-cache-methods)
// for crates/http-kernel/tests/data/http_cache_methods.json: for each case,
// for each request, the methods in the order of their calls, the trace, the
// status and the content.

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/demo/vendor/autoload.php';

use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\HttpKernel\HttpCache\CacheWasLockedException;
use Symfony\Component\HttpKernel\HttpCache\Esi;
use Symfony\Component\HttpKernel\HttpCache\HttpCache;
use Symfony\Component\HttpKernel\HttpCache\Store;
use Symfony\Component\HttpKernel\HttpKernelInterface;
use Symfony\Component\HttpKernel\TerminableInterface;

final class Backend implements HttpKernelInterface, TerminableInterface
{
    public function handle(Request $request, int $type = self::MAIN_REQUEST, bool $catch = true): Response
    {
        $response = new Response($request->headers->get('X-Added', 'none').' '.$request->getMethod());
        switch ($request->getPathInfo()) {
            case '/public':
                $response->setPublic()->setMaxAge(600);
                break;
            case '/etag':
                $response->setPublic()->setMaxAge(0)->setEtag('one');
                $response->isNotModified($request);
                break;
            case '/parts':
                $response->setContent('[<esi:include src="/public" />]');
                $response->headers->set('Surrogate-Control', 'content="ESI/1.0"');
                break;
        }

        return $response;
    }

    public function terminate(Request $request, Response $response): void
    {
    }
}

final class OwnCache extends HttpCache
{
    public array $calls = [];
    private bool $wasLocked = false;

    public function __construct(private string $change, HttpKernelInterface $kernel, Store $store)
    {
        parent::__construct($kernel, $store, new Esi(), ['debug' => true]);
    }

    public function handle(Request $request, int $type = HttpKernelInterface::MAIN_REQUEST, bool $catch = true): Response
    {
        $this->calls[] = 'handle '.$type;
        if ('handle' === $this->change && $request->headers->has('X-Stop')) {
            return new Response('stopped', 403);
        }

        return parent::handle($request, $type, $catch);
    }

    public function terminate(Request $request, Response $response): void
    {
        $this->calls[] = 'terminate';
        parent::terminate($request, $response);
    }

    protected function pass(Request $request, bool $catch = false): Response
    {
        $this->calls[] = 'pass';

        return parent::pass($request, $catch);
    }

    protected function invalidate(Request $request, bool $catch = false): Response
    {
        $this->calls[] = 'invalidate';
        if ('invalidate' === $this->change) {
            return $this->pass($request, $catch);
        }

        return parent::invalidate($request, $catch);
    }

    protected function lookup(Request $request, bool $catch = false): Response
    {
        $this->calls[] = 'lookup';
        if ('lookup' === $this->change && !$this->wasLocked) {
            $this->wasLocked = true;

            throw new CacheWasLockedException();
        }

        return parent::lookup($request, $catch);
    }

    protected function validate(Request $request, Response $entry, bool $catch = false): Response
    {
        $this->calls[] = 'validate';

        return parent::validate($request, $entry, $catch);
    }

    protected function fetch(Request $request, bool $catch = false): Response
    {
        $this->calls[] = 'fetch';

        return parent::fetch($request, $catch);
    }

    protected function forward(Request $request, bool $catch = false, ?Response $entry = null): Response
    {
        $this->calls[] = 'forward';
        if ('forward' === $this->change) {
            $request->headers->set('X-Added', 'added');
        }

        return parent::forward($request, $catch, $entry);
    }

    protected function isFreshEnough(Request $request, Response $entry): bool
    {
        $this->calls[] = 'isFreshEnough';

        return 'isFreshEnough' !== $this->change && parent::isFreshEnough($request, $entry);
    }

    protected function lock(Request $request, Response $entry): bool
    {
        $this->calls[] = 'lock';

        return parent::lock($request, $entry);
    }

    protected function store(Request $request, Response $response): void
    {
        $this->calls[] = 'store';
        if ('store' !== $this->change) {
            parent::store($request, $response);
        }
    }

    protected function processResponseBody(Request $request, Response $response): void
    {
        $this->calls[] = 'processResponseBody';
        parent::processResponseBody($request, $response);
    }
}

$cases = [];
foreach (['nothing', 'handle', 'invalidate', 'lookup', 'forward', 'isFreshEnough', 'store'] as $change) {
    $directory = sys_get_temp_dir().'/http_cache_methods_'.$change;
    (new Symfony\Component\Filesystem\Filesystem())->remove($directory);
    $cache = new OwnCache($change, new Backend(), new Store($directory));
    foreach (['GET /public', 'GET /public', 'POST /public', 'GET /public', 'GET /etag', 'GET /etag', 'GET /private', 'GET /parts', 'STOP /public'] as $wanted) {
        [$method, $path] = explode(' ', $wanted);
        $cache->calls = [];
        $request = Request::create($path, 'STOP' === $method ? 'GET' : $method);
        if ('STOP' === $method) {
            $request->headers->set('X-Stop', '1');
        }
        $response = $cache->handle($request);
        $cache->terminate($request, $response);
        ob_start();
        $response->sendContent();
        $cases[$change][] = [
            'request' => $wanted,
            'calls' => $cache->calls,
            'log' => $cache->getLog(),
            'status' => $response->getStatusCode(),
            'content' => ob_get_clean(),
        ];
    }
}
echo json_encode($cases, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
