<?php
// The router of an application, which is not the Router of Symfony, as the
// matcher of RouterListener and of HttpUtils, and the controller services
// called by name (scripts/record.sh own-router).
// crates/framework-bundle/tests/own_router_recorded.rs has the same classes.
//
//   php own_router.php

require '/demo/vendor/autoload.php';
require __DIR__.'/lib/typed.php';

use Symfony\Component\ErrorHandler\ErrorRenderer\HtmlErrorRenderer;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\RequestStack;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\HttpKernel\Controller\ControllerResolver;
use Symfony\Component\HttpKernel\Controller\ErrorController;
use Symfony\Component\HttpKernel\Event\RequestEvent;
use Symfony\Component\HttpKernel\EventListener\RouterListener;
use Symfony\Component\HttpKernel\Exception\HttpExceptionInterface;
use Symfony\Component\HttpKernel\HttpKernelInterface;
use Symfony\Component\Routing\Exception\MethodNotAllowedException;
use Symfony\Component\Routing\Exception\ResourceNotFoundException;
use Symfony\Component\Routing\Generator\UrlGeneratorInterface;
use Symfony\Component\Routing\Matcher\RequestMatcherInterface;
use Symfony\Component\Routing\Matcher\UrlMatcherInterface;
use Symfony\Component\Routing\RequestContext;
use Symfony\Component\Security\Http\HttpUtils;

/** Matches the path only. */
class PathRouter implements UrlMatcherInterface, UrlGeneratorInterface
{
    private RequestContext $context;

    public function __construct()
    {
        $this->context = new RequestContext();
    }

    public function match(string $pathinfo): array
    {
        return $this->find($pathinfo, 'path');
    }

    public function generate(string $name, array $parameters = [], int $referenceType = self::ABSOLUTE_PATH): string
    {
        return "http://localhost/made/$name/$referenceType";
    }

    public function setContext(RequestContext $context): void
    {
        $this->context = $context;
    }

    public function getContext(): RequestContext
    {
        return $this->context;
    }

    protected function find(string $path, string $by): array
    {
        return match ($path) {
            '/shop' => ['_route' => 'shop', '_controller' => 'shop.controller', 'by' => $by],
            '/post' => throw new MethodNotAllowedException(['POST', 'PUT'], 'Not so.'),
            '/broken' => throw new LogicException('The router is broken.'),
            default => throw new ResourceNotFoundException('Nothing here.'),
        };
    }
}

/** Matches the request. */
final class ShopRouter extends PathRouter implements RequestMatcherInterface
{
    public function matchRequest(Request $request): array
    {
        return $this->find($request->getPathInfo(), 'request '.$request->getMethod());
    }
}

/** Answers with what the request asks. */
final class EchoKernel implements HttpKernelInterface
{
    public function handle(Request $request, int $type = self::MAIN_REQUEST, bool $catch = true): Response
    {
        $exception = $request->attributes->get('exception');

        return new Response($request->attributes->get('_controller').' '.$exception->getStatusCode().' '.$type);
    }
}

$listen = static function (object $router, string $path): array {
    $request = Request::create($path);
    $listener = new RouterListener($router, new RequestStack());
    try {
        $listener->onKernelRequest(new RequestEvent(new EchoKernel(), $request, HttpKernelInterface::MAIN_REQUEST));
    } catch (Exception $e) {
        $http = $e instanceof HttpExceptionInterface ? [$e->getStatusCode(), $e->getHeaders()] : null;

        return [$e::class, $e->getMessage(), $http];
    }

    return $request->attributes->all();
};
$utils = static fn (object $router) => new HttpUtils($router, $router);
$check = static fn (object $router, string $path) => $utils($router)->checkRequestPath(Request::create($path), 'shop');

$cases = [];
foreach (['request' => new ShopRouter(), 'path' => new PathRouter()] as $name => $router) {
    foreach (['shop', 'post', 'other', 'broken'] as $path) {
        $cases["{$name}_router_listener_$path"] = static fn () => $listen($router, "/$path");
        $cases["{$name}_router_check_$path"] = static fn () => $check($router, "/$path");
    }
}
$cases += [
    'redirect_to_a_route' => static function () use ($utils) {
        $response = $utils(new ShopRouter())->createRedirectResponse(Request::create('/a'), 'shop', 301);

        return [$response->getStatusCode(), $response->getTargetUrl()];
    },
    'redirect_to_a_path' => static function () use ($utils) {
        $response = $utils(new ShopRouter())->createRedirectResponse(Request::create('/a'), '/b');

        return [$response->getStatusCode(), $response->getTargetUrl()];
    },
    'request_of_a_path' => static fn () => $utils(new ShopRouter())->createRequest(Request::create('/a'), '/b')->getPathInfo(),
    'uri_of_a_route' => static fn () => $utils(new ShopRouter())->generateUri(Request::create('/a'), 'shop'),
    'path_of_a_request' => static fn () => $utils(new ShopRouter())->checkRequestPath(Request::create('/a%20b'), '/a b'),
    'no_controller' => static fn () => (new ControllerResolver())->getController(Request::create('/a')),
    'a_controller' => static function () {
        $request = Request::create('/a');
        $request->attributes->set('_controller', $controller = static fn () => 1);

        return $controller === (new ControllerResolver())->getController($request);
    },
    'preview_of_an_error' => static fn () => (new ErrorController(new EchoKernel(), 'shop.error', new HtmlErrorRenderer()))->preview(Request::create('/a'), 404)->getContent(),
    'page_of_an_error' => static fn () => (new ErrorController(new EchoKernel(), 'shop.error', new HtmlErrorRenderer()))(new LogicException('No.'))->getStatusCode(),
];

$recorded = [];
foreach ($cases as $name => $case) {
    $recorded[] = ['name' => $name, 'outcome' => typed_call($case)];
}
echo json_encode($recorded, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
