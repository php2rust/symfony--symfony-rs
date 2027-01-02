<?php

/*
 * What ControllerResolver and ArgumentMetadataFactory say about the methods
 * of an object: crates/http-kernel/tests/data/object_controllers.json.
 */

use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\HttpKernel\Controller\ControllerResolver;
use Symfony\Component\HttpKernel\ControllerMetadata\ArgumentMetadataFactory;

require '/demo/vendor/autoload.php';

final class Pages
{
    public function switchAction(Request $request, ?string $code = null, int|string $page = 1, mixed ...$rest): Response
    {
        return new Response("code: $code");
    }

    public function __invoke(): Response
    {
        return new Response('invoked');
    }

    public function fail(): never
    {
        throw new LogicException('It failed.');
    }

    private function hidden(): void
    {
    }
}

$pages = new Pages();
$recorded = [];
foreach (['switchAction', 'SWITCHACTION', '__invoke', 'fail', 'hidden', 'switchActoin', 'unknown', null] as $method) {
    $request = Request::create('/');
    $request->attributes->set('_controller', null === $method ? $pages : [$pages, $method]);
    try {
        $controller = new ControllerResolver()->getController($request);
        $one = ['arguments' => []];
        foreach (new ArgumentMetadataFactory()->createArgumentMetadata($controller) as $argument) {
            $one['arguments'][] = [
                $argument->getName(),
                $argument->getType(),
                $argument->isVariadic(),
                $argument->hasDefaultValue(),
                $argument->hasDefaultValue() ? $argument->getDefaultValue() : null,
                $argument->isNullable(),
                $argument->getControllerName(),
            ];
        }
        $arguments = $one['arguments'] ? [$request, 'de'] : [];
        $one['content'] = $controller(...$arguments)->getContent();
    } catch (Throwable $e) {
        $one['error'] = $e->getMessage();
    }
    $recorded[$method ?? 'object'] = $one;
    unset($one);
}
echo json_encode($recorded, \JSON_PRETTY_PRINT | \JSON_THROW_ON_ERROR), "\n";
