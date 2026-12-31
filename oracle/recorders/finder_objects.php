<?php
// Finder and its files as a template uses them, as vectors for
// crates/finder/tests/data/objects.json (scripts/record.sh finder): each case
// is a list of method calls on one finder of a small folder, then the files
// that a loop gives.

require '/demo/vendor/autoload.php';

use Symfony\Component\Finder\Finder;
use Symfony\Component\Finder\SplFileInfo;

const FILES = [
    'b.html.twig' => '<p>b</p>',
    'a.txt' => 'the text',
    '.hidden' => '',
    'c' => '',
    'photos/2.jpg' => '22',
    'photos/old/1.jpg' => '1',
    'words/a10.txt' => 'ten',
    'words/a9.txt' => 'nine',
];
const FILE_METHODS = [
    'getRelativePath', 'getRelativePathname', 'getFilenameWithoutExtension', 'getContents', 'getFilename',
    'getExtension', 'getSize', 'isFile', 'isDir', 'getType',
];
$cases = [
    'files of the folder' => [['depth', '== 0'], ['files'], ['sortByName']],
    'folders' => [['depth', '== 0'], ['directories'], ['sortByName']],
    'files, then folders' => [['depth', 0], ['files'], ['sortByName'], ['directories']],
    'all files' => [['files'], ['sortByName']],
    'natural order' => [['files'], ['name', 'a*.txt'], ['sortByName', true]],
    'two depths' => [['files'], ['depth', ['> 0', '< 2']], ['sortByName']],
    'names' => [['files'], ['name', ['*.jpg', '*.twig']], ['notName', '1*'], ['sortByName']],
    'hidden files' => [['files'], ['depth', 0], ['ignoreDotFiles', false], ['sortByName']],
    'without a folder' => [['files'], ['exclude', 'photos'], ['sortByName']],
    'contents' => [['files'], ['contains', 'text'], ['sortByName']],
    'other contents' => [['files'], ['notContains', '/\w/'], ['sortByName']],
    'path' => [['path', 'old'], ['sortByName']],
    'other path' => [['files'], ['notPath', '/s\//'], ['sortByName']],
    'size' => [['files'], ['size', '>= 4'], ['sortByName']],
    'other order' => [['files'], ['sortByName'], ['reverseSorting']],
    'no files' => [['name', 'nothing']],
    'wrong depth' => [['depth', 'x']],
    'missing folder' => [['in', '/nothing/here']],
];

$folder = sys_get_temp_dir().'/finder_objects';
foreach (FILES as $name => $contents) {
    @mkdir(dirname("$folder/$name"), 0777, true);
    file_put_contents("$folder/$name", $contents);
}

function file_row(SplFileInfo $file): array
{
    $row = [];
    foreach (FILE_METHODS as $method) {
        if ($file->isDir() && in_array($method, ['getContents', 'getSize'], true)) {
            continue;
        }
        $row[$method] = $file->$method();
    }

    return $row;
}

$rows = [];
foreach ($cases as $name => $calls) {
    $finder = new Finder();
    $row = ['name' => $name, 'calls' => $calls];
    try {
        $same = true;
        $finder->in($folder);
        foreach ($calls as $call) {
            $same = $same && $finder === $finder->{$call[0]}(...array_slice($call, 1));
        }
        $row['same'] = $same;
        $row['files'] = [];
        foreach ($finder as $key => $file) {
            $row['files'][] = ['key' => substr($key, strlen($folder)), 'file' => file_row($file)];
        }
        $row['count'] = count($finder);
        $row['hasResults'] = $finder->hasResults();
    } catch (Throwable $e) {
        $row['error'] = [$e::class, $e->getMessage()];
    }
    $rows[] = $row;
}

$file = new SplFileInfo("$folder/a.txt", '', 'a.txt');
echo json_encode([
    'files' => FILES,
    'cases' => $rows,
    'file' => ['instanceof' => array_values(class_parents($file) + class_implements($file))],
    'finder' => ['instanceof' => array_values(class_implements(new Finder()))],
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
