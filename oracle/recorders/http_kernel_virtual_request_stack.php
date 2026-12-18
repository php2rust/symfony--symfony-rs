<?php
// symfony/http-kernel Debug/VirtualRequestStack vectors (scripts/record.sh
// http-kernel-virtual-request-stack) for
// crates/http-kernel/tests/data/virtual_request_stack.json. Upstream has
// no test for the class.
//
// Each scenario is a list of steps on a VirtualRequestStack over a new
// RequestStack ("decorated"): [step, argument, outcome]. Requests are
// named by their "_name" attribute; a name starting with "v" is a
// virtual request (it has a "_virtual_type" attribute). Steps:
//   push <name>, decorated-push <name>   outcome: null or [class, message]
//   pop, current, main, parent,
//   decorated-current                    outcome: the request's name or null

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/http-kernel', []);

use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\RequestStack;
use Symfony\Component\HttpKernel\Debug\VirtualRequestStack;

$scenarios = [
    'virtual after http' => [['push', 'a'], ['push', 'v1'], ['current', null], ['pop', null], ['pop', null]],
    'virtual only' => [['push', 'v1'], ['push', 'v2'], ['current', null], ['main', null], ['parent', null], ['decorated-current', null], ['pop', null], ['pop', null], ['pop', null]],
    'http after virtual' => [['push', 'v1'], ['push', 'a'], ['current', null], ['main', null], ['parent', null], ['decorated-current', null], ['pop', null], ['current', null], ['pop', null], ['pop', null]],
    'http only' => [['push', 'a'], ['push', 'b'], ['current', null], ['main', null], ['parent', null], ['decorated-current', null], ['pop', null], ['parent', null]],
    'decorated filled' => [['decorated-push', 'a'], ['decorated-push', 'b'], ['current', null], ['main', null], ['parent', null], ['push', 'v1'], ['pop', null], ['pop', null], ['main', null]],
    'empty' => [['current', null], ['main', null], ['parent', null], ['pop', null]],
];

$name = static fn (?Request $r): ?string => $r?->attributes->get('_name');
$request = static function (string $n): Request {
    $r = new Request();
    $r->attributes->set('_name', $n);
    if (str_starts_with($n, 'v')) {
        $r->attributes->set('_virtual_type', 'request');
    }

    return $r;
};

$out = [];
foreach ($scenarios as $title => $steps) {
    $decorated = new RequestStack();
    $stack = new VirtualRequestStack($decorated);
    $recorded = [];
    foreach ($steps as [$step, $argument]) {
        try {
            $outcome = match ($step) {
                'push' => $stack->push($request($argument)),
                'decorated-push' => $decorated->push($request($argument)),
                'pop' => $name($stack->pop()),
                'current' => $name($stack->getCurrentRequest()),
                'main' => $name($stack->getMainRequest()),
                'parent' => $name($stack->getParentRequest()),
                'decorated-current' => $name($decorated->getCurrentRequest()),
            };
        } catch (\Throwable $e) {
            $outcome = [$e::class, $e->getMessage()];
        }
        $recorded[] = [$step, $argument, $outcome];
    }
    $out[$title] = $recorded;
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
