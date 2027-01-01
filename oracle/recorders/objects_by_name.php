<?php
// The event dispatcher, a message bus and a workflow as an application's PHP
// code uses them, as typed JSON (scripts/record.sh objects-by-name).
// crates/{event-dispatcher,messenger,workflow}/tests/objects_by_name.rs build
// the same cases by name and call the methods by name on PHP values.
//
//   php objects_by_name.php event-dispatcher|messenger|workflow

require '/demo/vendor/autoload.php';
require __DIR__.'/lib/typed.php';
require '/work/upstream/symfony/workflow/Tests/Subject.php';

use Symfony\Component\EventDispatcher\EventDispatcher;
use Symfony\Component\Messenger\Envelope;
use Symfony\Component\Messenger\Handler\HandlersLocator;
use Symfony\Component\Messenger\MessageBus;
use Symfony\Component\Messenger\Middleware\HandleMessageMiddleware;
use Symfony\Component\Messenger\Stamp\BusNameStamp;
use Symfony\Component\Messenger\Stamp\DelayStamp;
use Symfony\Component\Messenger\Stamp\HandledStamp;
use Symfony\Component\Messenger\Stamp\StampInterface;
use Symfony\Component\Workflow\Definition;
use Symfony\Component\Workflow\MarkingStore\MethodMarkingStore;
use Symfony\Component\Workflow\Metadata\InMemoryMetadataStore;
use Symfony\Component\Workflow\Registry;
use Symfony\Component\Workflow\SupportStrategy\InstanceOfSupportStrategy;
use Symfony\Component\Workflow\Tests\Subject;
use Symfony\Component\Workflow\Transition;
use Symfony\Component\Workflow\Workflow;

final class OrderPlaced
{
    public array $log = [];
    public bool $stopped = false;

    public function isPropagationStopped(): bool
    {
        return $this->stopped;
    }
}

final class StoppableOrderPlaced implements Psr\EventDispatcher\StoppableEventInterface
{
    public array $log = [];
    public bool $stopped = false;

    public function isPropagationStopped(): bool
    {
        return $this->stopped;
    }
}

final class Listener
{
    public function first(object $event, string $name): void
    {
        $event->log[] = ['first', $name];
    }

    public function second(object $event, string $name): void
    {
        $event->log[] = ['second', $name];
    }

    public function stop(object $event): void
    {
        $event->stopped = true;
    }

    public function fail(): void
    {
        throw new DomainException('The order is refused.', 7);
    }
}

final class Message
{
    public function __construct(public string $text)
    {
    }
}

final class OwnStamp implements StampInterface
{
    public function getNote(): string
    {
        return 'own';
    }
}

final class WorkflowListener
{
    public array $log = [];

    public function guard(object $event): void
    {
        $this->log[] = [$event::class, $event->getTransition()->getName(), $event->getWorkflowName(),
            $event->getSubject()::class, $event->getMetadata('color', 'draft'), $event->isBlocked()];
        if ('refuse' === $event->getTransition()->getName()) {
            $event->setBlocked(true, 'Not today.');
        }
    }

    public function transition(object $event): void
    {
        $event->setContext(['by' => 'listener'] + $event->getContext());
    }

    public function completed(object $event): void
    {
        $this->log[] = [$event::class, $event->getContext(), array_keys($event->getMarking()->getPlaces())];
    }

    public function fail(): void
    {
        throw new DomainException('No transition.', 3);
    }
}

function events(): array
{
    $dispatcher = static function (array $listeners): EventDispatcher {
        $dispatcher = new EventDispatcher();
        $listener = new Listener();
        foreach ($listeners as [$method, $priority]) {
            $dispatcher->addListener('order.placed', [$listener, $method], $priority);
        }

        return $dispatcher;
    };

    return [
        'listeners_by_priority' => static function () use ($dispatcher) {
            $event = new OrderPlaced();
            $returned = $dispatcher([['second', 0], ['first', 5]])->dispatch($event, 'order.placed');

            return [$event->log, $returned === $event];
        },
        'the_class_is_the_name' => static function () {
            $event = new OrderPlaced();
            $dispatcher = new EventDispatcher();
            $dispatcher->addListener(OrderPlaced::class, [new Listener(), 'first']);
            $dispatcher->dispatch($event);

            return $event->log;
        },
        'a_stopped_event' => static function () use ($dispatcher) {
            $event = new StoppableOrderPlaced();
            $dispatcher([['first', 9], ['stop', 5], ['second', 0]])->dispatch($event, 'order.placed');

            return $event->log;
        },
        'an_event_that_cannot_stop' => static function () use ($dispatcher) {
            $event = new OrderPlaced();
            $dispatcher([['stop', 5], ['second', 0]])->dispatch($event, 'order.placed');

            return $event->log;
        },
        'has_listeners' => static fn () => [
            $dispatcher([['first', 0]])->hasListeners(),
            $dispatcher([['first', 0]])->hasListeners('order.placed'),
            $dispatcher([['first', 0]])->hasListeners('other'),
            (new EventDispatcher())->hasListeners(),
        ],
        'a_listener_that_throws' => static fn () => $dispatcher([['fail', 0]])->dispatch(new OrderPlaced(), 'order.placed'),
        'an_event_that_is_no_object' => static fn () => $dispatcher([])->dispatch('text'),
    ];
}

function messages(): array
{
    $bus = new MessageBus([new HandleMessageMiddleware(new HandlersLocator([
        Message::class => [static fn (Message $message) => 'fail' === $message->text
            ? throw new DomainException('The message is refused.', 7)
            : strtoupper($message->text)],
    ]))]);

    return [
        'the_result_of_a_handler' => static function () use ($bus) {
            $message = new Message('ship');
            $envelope = $bus->dispatch($message);

            return [$envelope::class, $envelope->last(HandledStamp::class)->getResult(),
                count($envelope->all(HandledStamp::class)), $envelope->getMessage() === $message];
        },
        'stamps_of_a_message' => static function () use ($bus) {
            $envelope = $bus->dispatch(new Message('ship'), [new DelayStamp(5), new BusNameStamp('shop'), new DelayStamp(7)]);

            return [array_keys($envelope->all()), $envelope->last(DelayStamp::class)->getDelay(),
                array_map(static fn ($stamp) => $stamp->getDelay(), $envelope->all(DelayStamp::class)),
                $envelope->last(BusNameStamp::class)->getBusName(), $envelope->last('None'), $envelope->all('None')];
        },
        'an_envelope_as_message' => static function () use ($bus) {
            $envelope = $bus->dispatch(new Envelope(new Message('ship'), [new DelayStamp(1)]), [new DelayStamp(2)]);

            return [$envelope->getMessage()->text, count($envelope->all(DelayStamp::class))];
        },
        'an_own_stamp' => static function () use ($bus) {
            $stamp = new OwnStamp();
            $envelope = $bus->dispatch(new Message('ship'), [$stamp]);

            return [$envelope->last(OwnStamp::class) === $stamp, $envelope->last(OwnStamp::class)->getNote()];
        },
        'an_envelope_does_not_change' => static function () {
            $envelope = new Envelope(new Message('ship'), [new DelayStamp(1)]);

            return [count($envelope->with(new DelayStamp(2), new BusNameStamp('a'))->all()),
                count($envelope->withoutAll(DelayStamp::class)->all()),
                count($envelope->withoutStampsOfType(StampInterface::class)->all()),
                count($envelope->all())];
        },
        'a_handler_that_throws' => static fn () => $bus->dispatch(new Message('fail')),
        'the_cause_of_a_failure' => static function () use ($bus) {
            try {
                $bus->dispatch(new Message('fail'));
            } catch (Throwable $e) {
                return [$e->getPrevious()::class, $e->getPrevious()->getMessage(), $e->getPrevious()->getCode()];
            }
        },
        'no_handler' => static fn () => $bus->dispatch(new stdClass()),
        'a_message_that_is_no_object' => static fn () => $bus->dispatch('text'),
        'a_stamp_that_is_no_stamp' => static fn () => $bus->dispatch(new Message('ship'), [new stdClass()]),
    ];
}

function workflows(): array
{
    $make = static function (array $listeners = [], ?WorkflowListener &$listener = null): Workflow {
        $listener = new WorkflowListener();
        $dispatcher = new EventDispatcher();
        foreach ($listeners as $event => $method) {
            $dispatcher->addListener($event, [$listener, $method]);
        }
        $places = ['draft', 'review', 'published'];
        $transitions = [new Transition('send', 'draft', 'review'), new Transition('refuse', 'draft', 'published')];
        $metadata = new InMemoryMetadataStore(['title' => 'Articles'], ['draft' => ['color' => 'red']]);

        return new Workflow(new Definition($places, $transitions, [], $metadata), new MethodMarkingStore(true), $dispatcher, 'article');
    };

    return [
        'the_questions_of_a_page' => static function () use ($make) {
            $workflow = $make();
            $subject = new Subject();

            return [$workflow->getName(), $workflow->can($subject, 'send'), $workflow->can($subject, 'none'),
                array_map(static fn ($t) => $t->getName(), $workflow->getEnabledTransitions($subject)),
                $workflow->getEnabledTransition($subject, 'send')->getTos(),
                $workflow->getEnabledTransition($subject, 'none'),
                $workflow->getMarking($subject)->getPlaces()];
        },
        'an_applied_transition' => static function () use ($make) {
            $workflow = $make();
            $subject = new Subject();
            $marking = $workflow->apply($subject, 'send', ['by' => 'editor']);

            return [$marking->getPlaces(), $marking->getContext(), $subject->getMarking(), $workflow->can($subject, 'send')];
        },
        'a_guard_that_refuses' => static function () use ($make) {
            $workflow = $make(['workflow.guard' => 'guard'], $listener);
            $subject = new Subject();
            $list = $workflow->buildTransitionBlockerList($subject, 'refuse');
            $messages = [];
            foreach ($list as $blocker) {
                $messages[] = $blocker->getMessage();
            }

            return [$messages, $workflow->can($subject, 'refuse'), $workflow->can($subject, 'send'), $listener->log];
        },
        'a_refused_transition' => static fn () => $make(['workflow.guard' => 'guard'])->apply(new Subject(), 'refuse'),
        'the_context_of_a_listener' => static function () use ($make) {
            $workflow = $make(['workflow.transition' => 'transition', 'workflow.completed' => 'completed'], $listener);
            $marking = $workflow->apply(new Subject(), 'send', ['by' => 'editor', 'note' => 'x']);

            return [$marking->getContext(), $listener->log];
        },
        'a_listener_that_throws' => static fn () => $make(['workflow.enter' => 'fail'])->apply(new Subject(), 'send'),
        'an_unknown_transition' => static fn () => $make()->apply(new Subject(), 'none'),
        'a_transition_of_another_place' => static function () use ($make) {
            $workflow = $make();
            $subject = new Subject();
            $workflow->apply($subject, 'send');
            $workflow->apply($subject, 'send');
        },
        'the_definition' => static function () use ($make) {
            $workflow = $make();
            $definition = $workflow->getDefinition();
            $store = $workflow->getMetadataStore();
            $send = $definition->getTransitions()[0];

            return [$definition->getInitialPlaces(), $definition->getPlaces(), $send->getName(),
                $store->getWorkflowMetadata(), $store->getPlaceMetadata('draft'), $store->getTransitionMetadata($send),
                $store->getMetadata('title'), $store->getMetadata('color', 'draft'), $store->getMetadata('color', $send),
                $definition->getMetadataStore()->getMetadata('title')];
        },
        'the_registry' => static function () use ($make) {
            $registry = new Registry();
            $registry->addWorkflow($make(), new InstanceOfSupportStrategy(Subject::class));
            $subject = new Subject();

            return [$registry->has($subject), $registry->has($subject, 'article'), $registry->has($subject, 'other'),
                $registry->has(new Message('x')), $registry->get($subject)->getName(),
                $registry->get($subject, 'article')->getName(), count($registry->all($subject))];
        },
        'no_workflow_for_the_object' => static function () {
            (new Registry())->get(new Subject());
        },
    ];
}

$cases = ['event-dispatcher' => events(...), 'messenger' => messages(...), 'workflow' => workflows(...)][$argv[1]]();
$recorded = [];
foreach ($cases as $name => $case) {
    $recorded[] = ['name' => $name, 'outcome' => typed_call($case)];
}
echo json_encode($recorded, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
