<?php

use GYDT\SampleResults\AcfContract;
use GYDT\SampleResults\ImportHistory;

if (PHP_SAPI !== 'cli' || $argc !== 2) {
    exit(1);
}
foreach (['contract', 'acf-contract', 'spectrum', 'import', 'import-history'] as $file) {
    require $argv[1] . '/' . $file . '.php';
}

function check(bool $ok, string $message): void
{
    if (!$ok) {
        throw new RuntimeException($message);
    }
}

$field = [
    'name' => 'sample_collection', 'type' => 'select', 'return_format' => 'value',
    'choices' => ['walk-in' => 'Walk-in', 'mail-in' => 'Mail-in'], 'default_value' => 'walk-in',
];
foreach ([
    [$field + ['allow_null' => 1], ''],
    [$field + ['required' => 1, 'allow_null' => 1], 'walk-in'],
    [array_replace($field, ['choices' => ['unspecified' => 'Unknown'] + $field['choices']]), 'unspecified'],
    [array_replace($field, ['default_value' => 'mail-in']), 'mail-in'],
] as [$select, $expected]) {
    $value = AcfContract::collectionValue($select);
    check($value === $expected, 'Unexpected collection selector value.');
    AcfContract::verify('sample_collection', $select, $value);
}

foreach (['alert', 'flag'] as $name) {
    foreach (['0', '1'] as $value) {
        AcfContract::verify($name, ['name' => $name, 'type' => 'true_false'], $value);
    }
}
foreach (['confirmatory' => ['no' => 'No', 'yes' => 'Yes'],
          'confirmatory_lab' => ['das' => 'DAS', 'substance' => 'Substance']] as $name => $choices) {
    $radio = compact('name', 'choices') + ['type' => 'radio', 'return_format' => 'label'];
    foreach (array_keys($choices) as $choice) {
        AcfContract::verify($name, $radio, $choice);
    }
    if ($name === 'confirmatory_lab') {
        AcfContract::verify($name, $radio + ['allow_null' => 1], '');
    }
}

// The database supplies completed imports in display order. WordPress decides
// which individual posts the current operator may read and edit.
final class WP_Post
{
    public string $post_type = 'results';
    public function __construct(public int $ID, public string $post_status, public string $post_title) {}
}

$wpdb = new class {
    public string $posts = 'posts';
    public string $postmeta = 'postmeta';
    public string $last_error = '';
    public function prepare(string $sql, ...$args): string { return $sql; }
    public function get_results(string $sql): array { return array_values($GLOBALS['posts']); }
};
function _prime_post_caches(...$args): void {}
function get_post(int $id): WP_Post { return $GLOBALS['posts'][$id]; }
function get_post_meta(int $id, string $name, bool $single): array { return ['1:2026-07-14']; }
function current_user_can(string $cap, int $id): bool { return !in_array($id, $GLOBALS['denied'][$cap], true); }
function get_edit_post_link(WP_Post $post, string $context): string { return "edit/$post->ID"; }
function esc_url_raw(string $url): string { return $url; }
function wp_create_nonce(string $action): string { return $action; }

$page = new ReflectionMethod(ImportHistory::class, 'page');
$hidden = ['through' => 0, 'ids' => []];
$day = '2026-07-14';
$denied = ['read_post' => [30, 6], 'edit_post' => [29]];
$posts = [1 => new WP_Post(1, 'future', 'Scheduled')];
$only = $page->invoke(null, $day, $hidden, 0);
check($only['total'] === 1 && $only['rows'][0]['status'] === 'Scheduled', 'Scheduled upload was not counted.');
for ($id = 30; $id >= 2; --$id) {
    $status = [30 => 'private', 29 => 'draft', 28 => 'pending', 27 => 'draft', 6 => 'private', 4 => 'trash'][$id] ?? 'publish';
    $posts[$id] = new WP_Post($id, $status, "Result $id");
}
krsort($posts);
$first = $page->invoke(null, $day, $hidden, 0);
$second = $page->invoke(null, $day, $hidden, $first['next_before']);
$ids = array_column(array_merge($first['rows'], $second['rows']), 'id');
check($first['total'] === 27 && count($first['rows']) === 25 && $second['next_before'] === 0
    && $ids === array_values(array_diff(range(30, 1), [30, 6, 4])), 'Visibility and page boundaries differ.');
check($first['clear']['id'] === 29 && $first['rows'][0]['review_url'] === null
    && $first['rows'][2]['review_url'] === 'edit/27', 'Restricted clear boundary or review link.');
$denied['read_post'][] = $first['next_before'];
$hidden['ids'][] = 29;
$fresh = $page->invoke(null, $day, $hidden, $first['next_before']);
check($fresh['total'] === 26 && $fresh['before'] === 0 && $fresh['clear']['id'] === 28
    && count($fresh['rows']) === 25 && $fresh['next_before'] === 0, 'Revoked cursor or hidden upload changed the total.');
echo "Collection choices and permission-aware history, navigation and totals verified.\n";
