<?php
// A request, its bags and the request stack as PHP code uses them, as typed
// JSON (scripts/record.sh http-foundation-request).
// crates/http-foundation/tests/request_object_recorded.rs builds the same cases by
// name with the PHP objects of the port.
//
//   php http_foundation_request_object.php

require '/demo/vendor/autoload.php';
require __DIR__ . '/lib/typed.php';

use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\RequestStack;
use Symfony\Component\HttpFoundation\Session\Session;
use Symfony\Component\HttpFoundation\Session\SessionBagInterface;
use Symfony\Component\HttpFoundation\Session\Storage\MockArraySessionStorage;

$request = static fn () => Request::create('/shop/cart?page=2&sort[name]=asc&n=12ab');

$session = static function () {
    $session = new Session(new MockArraySessionStorage());
    $session->start();

    return $session;
};

$cases = [
    'an_attribute_that_is_set_stays' => static function () use ($request) {
        $r = $request();
        $r->attributes->set('a', 1);
        $r->attributes->add(['b' => 2, 7 => 'seven']);
        $r->attributes->remove('a');

        return [$r->attributes->all(), $r->attributes->has('a'), $r->attributes->count()];
    },
    'replaced_query' => static function () use ($request) {
        $r = $request();
        $r->query->replace(['x' => '1']);

        return [$r->query->all(), $r->query->keys(), count($r->query)];
    },
    'the_typed_getters' => static function () use ($request) {
        $q = $request()->query;

        return [$q->getInt('page'), $q->getInt('none', 5), $q->getString('n'), $q->getAlpha('n'),
            $q->getAlnum('n'), $q->getDigits('n'), $q->getBoolean('none', true), $q->all('sort'),
            $q->filter('page', 0, FILTER_VALIDATE_INT), $q->filter('none', 'x')];
    },
    'a_number_is_no_bool' => static fn () => $request()->query->getBoolean('page'),
    'an_array_is_no_scalar' => static fn () => $request()->query->get('sort'),
    'a_scalar_is_no_array' => static fn () => $request()->query->all('page'),
    'an_input_bag_refuses_objects' => static fn () => $request()->query->set('a', new stdClass()),
    'the_headers' => static function () use ($request) {
        $h = $request()->headers;
        $h->replace(['X-One' => 'a', 'X-Two' => ['b', 'c']]);
        $h->set('x-two', 'd', false);
        $h->add(['X-Three' => null]);
        $h->addCacheControlDirective('max-age', '60');
        $h->addCacheControlDirective('no-store');
        $h->removeCacheControlDirective('max-age');

        return [$h->all(), $h->all('X-TWO'), $h->get('x-one'), $h->get('none', 'default'),
            $h->has('X-Three'), $h->contains('x-two', 'c'), $h->hasCacheControlDirective('no-store'),
            $h->getCacheControlDirective('no-store'), $h->keys(), count($h), (string) $h];
    },
    'a_loop_over_a_bag_has_text_keys' => static function () use ($request) {
        $r = $request();
        $r->attributes->replace([7 => 'seven', 'a' => 1]);
        $pairs = [];
        foreach ($r->attributes as $key => $value) {
            $pairs[] = [$key, $value];
        }

        return $pairs;
    },
    'the_setters_of_the_request' => static function () use ($request) {
        $r = $request();
        $r->setMethod('PUT');
        $r->setLocale('fr');
        $r->setRequestFormat('json');

        return [$r->getMethod(), $r->getLocale(), $r->getRequestFormat(), $r->server->get('REQUEST_METHOD')];
    },
    'a_duplicate_is_another_request' => static function () use ($request) {
        $r = $request();
        $r->attributes->set('a', 1);
        $d = $r->duplicate(['page' => '3']);
        $d->attributes->set('a', 2);

        return [$r === $d, $r->attributes->get('a'), $d->attributes->get('a'), $d->query->all()];
    },
    'a_created_request' => static function () {
        $r = Request::create('https://shop.test/cart?a=1', 'POST', ['b' => '2'], ['c' => '3'], [], ['HTTP_ACCEPT' => 'text/plain'], 'body');

        return [$r->getMethod(), $r->getUri(), $r->query->all(), $r->request->all(), $r->cookies->get('c'), $r->headers->get('accept'), $r->getContent()];
    },
    'a_created_request_with_defaults' => static function () {
        $r = Request::create('/cart', 'GET', ['b' => '2']);

        return [$r->getMethod(), $r->getUri(), $r->query->all(), $r->request->all(), $r->headers->has('accept')];
    },
    'a_created_request_without_a_valid_uri' => static fn () => Request::create('http://[x'),
    'the_text_of_a_request' => static function () {
        $r = Request::create('http://shop.test/cart?a=1', 'POST', [], ['c' => '3'], [], [], 'body');

        return [(string) $r, $r->__toString()];
    },
    'a_new_request' => static function () {
        $r = new Request(['a' => '1'], ['b' => '2'], ['c' => '3'], ['d' => '4'], [], ['HTTP_HOST' => 'shop.test'], 'body');

        return [$r->query->all(), $r->request->all(), $r->attributes->all(), $r->cookies->all(), $r->getHost(), $r->getContent()];
    },
    'the_stack_gives_the_same_objects' => static function () use ($request) {
        $s = new RequestStack();
        $main = $request();
        $sub = $request();
        $empty = [$s->getCurrentRequest(), $s->getMainRequest(), $s->getParentRequest(), $s->pop()];
        $s->push($main);
        $s->push($sub);

        return [$empty, $s->getCurrentRequest() === $sub, $s->getMainRequest() === $main,
            $s->getParentRequest() === $main, $s->pop() === $sub, $s->getParentRequest()];
    },
    'the_bags_of_a_session' => static function () use ($session) {
        $s = $session();
        $flashes = $s->getBag('flashes');
        $flashes->add('notice', 'saved');
        $s->getFlashBag()->add('notice', 'sent');
        $attributes = $s->getBag('attributes');
        $attributes->set('cart', 7);
        $s->set('locale', 'fr');

        return [$flashes->getName(), $flashes->getStorageKey(), $flashes->peek('notice'), $flashes->clear(), $flashes->all(),
            $attributes->getName(), $attributes->getStorageKey(), $attributes->has('cart'), $attributes->get('none', 'default'), $attributes->all(),
            $s->get('cart'), $attributes->remove('cart'), $attributes->clear(), $s->all(), $flashes instanceof SessionBagInterface];
    },
    'the_metadata_bag_of_a_session' => static function () use ($session) {
        $m = $session()->getMetadataBag();
        $before = $m->getCreated() === $m->getLastUsed();
        $m->stampNew(60);
        $m->setName('meta');

        return [$before, $m->getLifetime(), $m->getName(), $m->getStorageKey(), $m->clear()];
    },
    'an_unknown_bag_of_a_session' => static fn () => $session()->getBag('none'),
    'no_session' => static fn () => (new RequestStack())->getSession(),
];

$recorded = [];
foreach ($cases as $name => $case) {
    $recorded[] = ['name' => $name, 'outcome' => typed_call($case)];
}
echo json_encode($recorded, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
