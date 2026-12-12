<?php
// Optional CLI integration check for disposable, isolated Docker databases only.
use GYDT\SampleResults\SubmissionLock;

if (PHP_SAPI !== 'cli' || $argc !== 3 || !in_array($argv[2], ['qa-mariadb', 'qa-mysql'], true)) {
    exit(2);
}
require $argv[1] . '/submission-lock.php';
define('DB_NAME', 'gydt_synthetic');
mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);

$wpdb = new class($argv[2]) {
    public mysqli $dbh;
    public string $posts = 'synthetic_posts';
    public int $reconnect_retries = 5;
    public bool $ready = true;
    public function __construct(string $host) {
        $this->dbh = new mysqli($host, 'root', '', DB_NAME);
    }
    public function query(string $sql): bool {
        return $this->dbh->query($sql);
    }
    public function close(): bool {
        return $this->dbh->close();
    }
};
function verify(bool $condition, string $description): void {
    if (!$condition) {
        throw new RuntimeException($description . ' ' . SubmissionLock::problem());
    }
}

$wpdb->query('CREATE TEMPORARY TABLE synthetic_posts (id INT) ENGINE=InnoDB');
$wpdb->query('START TRANSACTION');
$wpdb->query('INSERT INTO synthetic_posts VALUES (1)');
verify(!SubmissionLock::acquire() && !SubmissionLock::busy(), 'Ambient transaction accepted');
$wpdb->query('ROLLBACK');
$wpdb->query('SET autocommit=0');
verify(!SubmissionLock::acquire(), 'Disabled autocommit accepted');
$wpdb->query('SET autocommit=1');
$peer = new mysqli($argv[2], 'root', '', DB_NAME);
$name = (new ReflectionMethod(SubmissionLock::class, 'name'))->invoke(null);
foreach (['rollback', 'commit'] as $finish) {
    verify(SubmissionLock::acquire() && SubmissionLock::inAutocommit(), 'Cannot lock writer');
    verify($peer->query("SELECT GET_LOCK('$name', 0)")->fetch_row()[0] === '0', 'Concurrent writer acquired lock');
    verify(SubmissionLock::begin() && SubmissionLock::inTransaction(), 'Cannot verify transaction');
    $wpdb->query('SAVEPOINT gydt_import_write');
    $wpdb->query('INSERT INTO synthetic_posts VALUES (2)');
    verify(SubmissionLock::inTransaction(), 'Lost transaction');
    $wpdb->query('RELEASE SAVEPOINT gydt_import_write');
    verify(SubmissionLock::$finish() && SubmissionLock::inAutocommit(), 'Failed ' . $finish);
    SubmissionLock::release();
    verify($peer->query("SELECT GET_LOCK('$name', 0)")->fetch_row()[0] === '1', 'Lock not available to next writer');
    $peer->query("SELECT RELEASE_LOCK('$name')");
    verify(!SubmissionLock::held() && $wpdb->reconnect_retries === 5, 'Lock not released');
}
verify($wpdb->dbh->query('SELECT id FROM synthetic_posts')->fetch_all() === [['2']], 'Unexpected rows');
echo "Verified transaction state, advisory lock, rollback and commit on " . $wpdb->dbh->server_info . "\n";
