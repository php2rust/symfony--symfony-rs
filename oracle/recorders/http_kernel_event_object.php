<?php
// The events of the kernel as a listener in PHP uses them
// (scripts/record.sh http-kernel-events). Each case makes an event and calls
// its methods; the record has the calls and what each of them gives, so
// crates/http-kernel/tests/event_object_recorded.rs makes the same calls by
// name.
//
//   php http_kernel_event_object.php

require '/demo/vendor/autoload.php';

use Symfony\Component\HttpFoundation\RedirectResponse;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\HttpKernel\Event\ControllerArgumentsEvent;
use Symfony\Component\HttpKernel\Event\ExceptionEvent;
use Symfony\Component\HttpKernel\Event\FinishRequestEvent;
use Symfony\Component\HttpKernel\Event\KernelEvent;
use Symfony\Component\HttpKernel\Event\RequestEvent;
use Symfony\Component\HttpKernel\Event\ResponseEvent;
use Symfony\Component\HttpKernel\Event\TerminateEvent;
use Symfony\Component\HttpKernel\Event\ViewEvent;
use Symfony\Component\HttpKernel\EventListener\DisallowRobotsIndexingListener;
use Symfony\Component\HttpKernel\HttpKernelInterface;

$kernel = new class implements HttpKernelInterface {
    public function handle(Request $request, int $type = self::MAIN_REQUEST, bool $catch = true): Response
    {
        return new Response();
    }
};
$request = Request::create('/page');
$arguments = static fn () => new ControllerArgumentsEvent($kernel, static fn (string $name, int $page = 1) => null, ['x'], $request, 1);

// [the event, the calls]; '@...' is an argument that is an object
$all = [['getRequest'], ['getRequestType'], ['isMainRequest'], ['isPropagationStopped']];
$cases = [
    'a_request_without_a_response' => [static fn () => new RequestEvent($kernel, $request, 2), [...$all, ['hasResponse'], ['getResponse']]],
    'a_request_with_a_response' => [static fn () => new RequestEvent($kernel, $request, 1), [...$all, ['setResponse', '@redirect'], ['hasResponse'], ['getResponse'], ['isPropagationStopped']]],
    'a_stopped_event' => [static fn () => new FinishRequestEvent($kernel, $request, 1), [...$all, ['stopPropagation'], ['isPropagationStopped']]],
    'a_wrong_response' => [static fn () => new RequestEvent($kernel, $request, 1), [['setResponse', 'text'], ['hasResponse']]],
    'a_wrong_response_of_an_exception' => [static fn () => new ExceptionEvent($kernel, $request, 1, new LogicException('first')), [['setResponse', '@exception'], ['setThrowable', 'text'], ['hasResponse']]],
    'a_response' => [static fn () => new ResponseEvent($kernel, $request, 1, new Response('first')), [...$all, ['getResponse'], ['setResponse', '@redirect'], ['getResponse'], ['isPropagationStopped'], ['setResponse', null]]],
    'a_view' => [static fn () => new ViewEvent($kernel, $request, 1, ['a' => 1]), [...$all, ['getControllerResult'], ['setControllerResult', ['b' => 2]], ['getControllerResult'], ['hasResponse'], ['setResponse', '@redirect'], ['getResponse'], ['isPropagationStopped']]],
    'an_exception' => [static fn () => new ExceptionEvent($kernel, $request, 1, new LogicException('first')), [...$all, ['getThrowable'], ['setThrowable', '@exception'], ['getThrowable'], ['isAllowingCustomResponseCode'], ['allowCustomResponseCode'], ['isAllowingCustomResponseCode'], ['isKernelTerminating'], ['setResponse', '@redirect'], ['getResponse'], ['isPropagationStopped']]],
    'the_end' => [static fn () => new TerminateEvent($kernel, $request, new Response('last')), [...$all, ['getResponse']]],
    'the_arguments' => [$arguments, [...$all, ['getArguments'], ['getNamedArguments'], ['setArguments', ['y', 2]], ['getArguments'], ['getNamedArguments'], ['getAttributes']]],
];

function shown(mixed $value): mixed
{
    return match (true) {
        $value instanceof Response => $value::class.' '.$value->getStatusCode(),
        $value instanceof Request => $value::class.' '.$value->getPathInfo(),
        $value instanceof Throwable => $value::class.' '.$value->getMessage(),
        default => $value,
    };
}

$recorded = [];
foreach ($cases as $name => [$make, $calls]) {
    $event = $make();
    $results = [];
    foreach ($calls as $call) {
        $given = array_map(static fn ($argument) => match ($argument) {
            '@redirect' => new RedirectResponse('/other'),
            '@exception' => new InvalidArgumentException('second'),
            default => $argument,
        }, array_slice($call, 1));
        try {
            $result = ['gives' => shown($event->{$call[0]}(...$given))];
        } catch (TypeError $e) {
            $result = ['throws' => preg_replace('/, called in .*/', '', $e->getMessage())];
        }
        $results[] = ['method' => $call[0], 'arguments' => array_slice($call, 1)] + $result;
    }
    $recorded[] = [
        'name' => $name, 'class' => $event::class, 'calls' => $results,
        'is' => array_map(static fn ($class) => $event instanceof $class, [KernelEvent::class => KernelEvent::class, RequestEvent::class => RequestEvent::class, ResponseEvent::class => ResponseEvent::class]),
    ];
}

// A listener of an application that calls the Symfony listener it decorates.
$event = new ResponseEvent($kernel, $request, 1, new Response('first'));
$decorated = new DisallowRobotsIndexingListener();
$recorded[] = [
    'name' => 'a_decorated_listener',
    'gives' => $decorated->onResponse($event),
    'header' => $event->getResponse()->headers->get('X-Robots-Tag'),
    'has_other_method' => method_exists($decorated, 'onKernelResponse'),
];
echo json_encode($recorded, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
