<?php
// Autoloads the Symfony components symfony/demo does not install from their
// pinned checkouts in upstream/ (upstream.tsv), after the demo's Composer
// autoloader: a class the demo installs is still loaded from vendor/.
//
// The FrameworkExtension recorder needs them for the sections that register
// services of these components, objects_by_name.php for its messages and
// workflows.

spl_autoload_register(static function (string $class): void {
    foreach ([
        'Symfony\\Component\\Serializer\\' => 'serializer',
        'Symfony\\Component\\JsonStreamer\\' => 'json-streamer',
        'Symfony\\Component\\Lock\\' => 'lock',
        'Symfony\\Component\\Semaphore\\' => 'semaphore',
        'Symfony\\Component\\RateLimiter\\' => 'rate-limiter',
        'Symfony\\Component\\Messenger\\' => 'messenger',
        'Symfony\\Component\\Scheduler\\' => 'scheduler',
        'Symfony\\Component\\Workflow\\' => 'workflow',
        'Symfony\\Component\\Notifier\\' => 'notifier',
        'Symfony\\Component\\Webhook\\' => 'webhook',
        'Symfony\\Component\\RemoteEvent\\' => 'remote-event',
    ] as $prefix => $package) {
        if (str_starts_with($class, $prefix)) {
            $file = "/work/upstream/symfony/$package/".str_replace('\\', '/', substr($class, \strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }

            return;
        }
    }
});
