<?php
// Exceptions that an application declares, as the kernel and its error
// listener treat them (scripts/record.sh http-kernel-thrown). Each case
// throws one in a controller; the record has what the exception answers and
// the answer of the kernel, so crates/http-kernel/tests/thrown_recorded.rs
// makes an object with the same answers.
//
//   php http_kernel_thrown.php

require '/demo/vendor/autoload.php';

use Psr\Log\AbstractLogger;
use Symfony\Component\ErrorHandler\Exception\FlattenException;
use Symfony\Component\EventDispatcher\EventDispatcher;
use Symfony\Component\HttpFoundation\Exception\BadRequestException;
use Symfony\Component\HttpFoundation\Exception\SessionNotFoundException;
use Symfony\Component\HttpFoundation\Exception\UnexpectedValueException;
use Symfony\Component\HttpFoundation\File\Exception\FileNotFoundException;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\HttpKernel\Controller\ControllerResolver;
use Symfony\Component\HttpKernel\EventListener\ErrorListener;
use Symfony\Component\HttpKernel\Exception\ConcurrentRequestHttpException;
use Symfony\Component\HttpKernel\Exception\HttpExceptionInterface;
use Symfony\Component\HttpKernel\Exception\NotFoundHttpException;
use Symfony\Component\HttpKernel\Exception\ServiceUnavailableHttpException;
use Symfony\Component\HttpKernel\Exception\UnprocessableEntityHttpException;
use Symfony\Component\HttpKernel\HttpKernel;

class NoProduct extends NotFoundHttpException {}
class Closed extends ServiceUnavailableHttpException {}
class Stop extends LogicException {}
class Broken extends Error {}
class Teapot extends Exception implements HttpExceptionInterface
{
    public function getStatusCode(): int { return 418; }
    public function getHeaders(): array { return ['X-Tea' => 'green']; }
}

final class Log extends AbstractLogger
{
    public array $lines = [];

    public function log($level, $message, array $context = []): void
    {
        // the file and the line are those of this recorder
        $this->lines[] = [$level, preg_replace('/ at \S+ line \d+$/', '', $message)];
    }
}

// [the exception, the settings of framework.exceptions]
$cases = [
    'an_own_not_found' => [new NoProduct('No mug', null, 5, ['X-A' => 'b']), []],
    'an_own_unavailable' => [new Closed(120, 'Closed'), []],
    'an_own_status' => [new Teapot('Short'), []],
    'an_own_logic_exception' => [new Stop('Stop'), []],
    'an_own_error' => [new Broken('Broken'), []],
    'a_setting_for_the_parent' => [new Stop('Stop'), [LogicException::class => ['status_code' => 409, 'log_level' => 'notice']]],
    'a_setting_for_the_interface' => [new Teapot('Short'), [HttpExceptionInterface::class => ['status_code' => 410, 'log_level' => null]]],
    'a_setting_with_the_same_status' => [new NoProduct('No mug'), [NotFoundHttpException::class => ['status_code' => 404, 'log_level' => 'info']]],
    'a_previous_one' => [new NoProduct('No mug', new Stop('Stop')), []],
    'a_class_of_the_kernel' => [new UnprocessableEntityHttpException('Wrong'), []],
    'a_class_below_a_class_of_the_kernel' => [new ConcurrentRequestHttpException('key', 'factory'), []],
    'a_class_of_php' => [new InvalidArgumentException('Wrong'), []],
    'a_setting_for_a_parent_in_php' => [new InvalidArgumentException('Wrong'), [LogicException::class => ['status_code' => 400, 'log_level' => null]]],
    'an_error_of_php' => [new TypeError('Wrong'), []],
    'a_bad_request' => [new BadRequestException('Input value "p" cannot be converted to "int".'), []],
    'a_missing_session' => [new SessionNotFoundException(), []],
    'an_unexpected_value' => [new UnexpectedValueException('Wrong'), []],
    'a_setting_for_a_parent_of_a_file_exception' => [new FileNotFoundException('/none'), [RuntimeException::class => ['status_code' => 410, 'log_level' => 'info']]],
];

$recorded = [];
foreach ($cases as $name => [$exception, $settings]) {
    $settings = array_map(static fn ($setting) => $setting + ['log_channel' => null], $settings);
    $page = static fn (Throwable $exception) => new Response(json_encode([
        $exception::class,
        FlattenException::createFromThrowable($exception)->getStatusCode(),
        $exception->getPrevious() ? $exception->getPrevious()::class : null,
    ]));
    $log = new Log();
    $dispatcher = new EventDispatcher();
    $dispatcher->addSubscriber(new ErrorListener($page, $log, false, $settings));
    $kernel = new HttpKernel($dispatcher, new ControllerResolver(), handleAllThrowables: true);
    $request = Request::create('/page');
    $request->attributes->set('_controller', static fn () => throw $exception);
    $response = $kernel->handle($request);
    $headers = $response->headers->all();
    unset($headers['date'], $headers['cache-control']);
    $http = $exception instanceof HttpExceptionInterface;
    $recorded[] = [
        'case' => $name,
        'class' => $exception::class,
        'above' => [...array_values(class_parents($exception)), ...array_values(class_implements($exception))],
        'message' => $exception->getMessage(),
        'code' => $exception->getCode(),
        'status_code' => $http ? $exception->getStatusCode() : null,
        'headers' => $http ? $exception->getHeaders() : [],
        'previous' => $exception->getPrevious() ? $exception->getPrevious()::class : null,
        'settings' => $settings,
        'status' => $response->getStatusCode(),
        'sent' => $headers,
        'page' => json_decode($response->getContent()),
        'log' => $log->lines,
    ];
}
echo json_encode($recorded, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
