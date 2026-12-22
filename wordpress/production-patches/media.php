<?php

namespace GYDT\SampleResults;

final class MediaReview extends \RuntimeException
{
    public function __construct(string $sampleId, bool $rolledBack)
    {
        $reason = $rolledBack
            ? 'No draft was saved, but media cleanup was incomplete.'
            : 'Reserved media already exists for this ZIP.';
        parent::__construct($reason . ' Keep the ZIP. Ask an administrator to check reserved uploads and temporary files'
            . ' before retrying. Reference ' . self::reference($sampleId) . '.');
    }

    public static function reference(string $sampleId): string
    {
        return 'GYDT-' . substr(hash('sha256', $sampleId), 0, 12);
    }
}

// A result owns a fresh subdirectory in each applicable WordPress upload month.
// Never adopt an existing directory, even on retry after an interrupted write.
final class MediaFiles
{
    private array $directories = [];
    private array $files = [];
    private array $temps = [];
    private array $types = [];

    public function __construct(private readonly string $sampleId)
    {
        if (!Package::validSampleId($sampleId)) {
            throw new Rejection('Invalid sample ID.');
        }
    }

    public static function name(Package $package, bool $spectrum): string
    {
        $stem = Package::filenameStem($package->data['submission_number']);
        $ext = $spectrum ? '.0' : Package::photoExtension($package->photo);
        $name = $stem . $ext;
        // Keep the verified ZIP member and submission number intact. Use a stable
        // storage alias only where core would rename this custom title.
        if (sanitize_file_name($name) !== $name || preg_match('/-(?:\d+x\d+|scaled|rotated)$/D', $stem)) {
            $name = 'sample-' . hash('sha256', $stem) . $ext;
        }
        if (sanitize_file_name($name) !== $name) {
            throw new Rejection('WordPress cannot preserve the media filename. Check the site’s filename filters.');
        }
        return $name;
    }

    public function check(string $date): void
    {
        $uploads = wp_upload_dir($date, false);
        if (!empty($uploads['error']) || empty($uploads['path']) || empty($uploads['url'])) {
            throw new Rejection('The WordPress uploads folder is unavailable.');
        }
        $directory = $uploads['path'] . '/gydt-' . $this->sampleId;
        if (file_exists($directory) || is_link($directory)) {
            throw new MediaReview($this->sampleId, false);
        }
        $parent = dirname($directory);
        while (!file_exists($parent) && dirname($parent) !== $parent) {
            $parent = dirname($parent);
        }
        if (!is_dir($parent) || !is_writable($parent) || !is_writable(get_temp_dir())) {
            throw new Rejection('WordPress needs writable uploads and temporary folders. Ask an administrator to check storage.');
        }
    }

    public function reserve(string $date): string
    {
        $uploads = wp_upload_dir($date);
        $base = empty($uploads['error']) ? realpath($uploads['path']) : false;
        if (!$base || !Import::lockedTransaction()) {
            throw new UnknownOutcome();
        }
        $path = $base . '/gydt-' . $this->sampleId;
        if (!isset($this->directories[$path])) {
            if (!@mkdir($path, 0755)) {
                throw new Rejection('Cannot reserve a new media folder. Check storage or reconcile an earlier import.');
            }
            // If identity cannot be established, report the reservation but never remove it.
            $this->directories[$path] = [];
            $this->directories[$path] = self::identity($path, true);
        }
        if (!self::same($path, $this->directories[$path], true)) {
            throw new UnknownOutcome();
        }
        return $path;
    }

    public function sideload(array $upload, string $date, string $directory): array
    {
        $scope = static function (array $paths) use ($directory): array {
            if (empty($paths['error']) && realpath($paths['path']) === dirname($directory)) {
                $suffix = '/' . basename($directory);
                foreach (['path', 'url', 'subdir'] as $part) {
                    $paths[$part] .= $suffix;
                }
            }
            return $paths;
        };
        add_filter('upload_dir', $scope, PHP_INT_MAX);
        try {
            return wp_handle_sideload($upload, ['test_form' => false], $date);
        } finally {
            remove_filter('upload_dir', $scope, PHP_INT_MAX);
        }
    }

    public function temporary(string $name): string
    {
        $type = str_ends_with($name, '.0') ? 'spectrum' : 'photo';
        $this->types[$type] = true;
        $path = wp_tempnam(MediaReview::reference($this->sampleId) . '-' . $type);
        if (!$path) {
            throw new Rejection('WordPress could not create a temporary media file. Check disk space and permissions.');
        }
        $this->temps[$path] = [];
        $this->temps[$path] = self::identity($path);
        return $path;
    }

    private static function identity(string $path, bool $directory = false): array
    {
        clearstatcache(true, $path);
        $stat = @lstat($path);
        if (!$stat || !$stat['ino'] || is_link($path) || !($directory ? is_dir($path) : is_file($path))) {
            throw new UnknownOutcome();
        }
        return [$stat['dev'], $stat['ino']];
    }

    private static function same(string $path, array $identity, bool $directory = false): bool
    {
        try {
            return self::identity($path, $directory) === $identity;
        } catch (UnknownOutcome) {
            return false;
        }
    }

    public function created(string $path, $stream): void
    {
        $stat = fstat($stream);
        if (!$stat || !isset($this->directories[dirname($path)])
            || !self::same(dirname($path), $this->directories[dirname($path)], true)
            || !self::same($path, [$stat['dev'], $stat['ino']])) {
            throw new UnknownOutcome();
        }
        $this->files[$path] = [$stat['dev'], $stat['ino']];
    }

    // Limit tracking to the specific attachment and names explicitly reported
    // by core's metadata updates inside our newly reserved directory.
    public function derivatives(int $id, string $path): void
    {
        // Core computes relative attachment metadata from its configured upload
        // path. Keep that spelling for core and canonicalize only ownership checks.
        $original = realpath($path);
        if (!$original || is_link($path) || !$this->owns($original)) {
            throw new UnknownOutcome();
        }
        $directory = dirname($original);
        $track = function ($metadata, int $attachment) use ($id, $directory, $original) {
            if ($attachment === $id && is_array($metadata)) {
                $names = array_column($metadata['sizes'] ?? [], 'file');
                if (isset($metadata['file'])) {
                    $names[] = basename($metadata['file']);
                }
                foreach ($names as $name) {
                    if (!is_string($name) || $name === '' || basename($name) !== $name) {
                        throw new UnknownOutcome();
                    }
                    $file = $directory . '/' . $name;
                    if ($file !== $original && !str_starts_with($name, pathinfo($original, PATHINFO_FILENAME) . '-')) {
                        // A filter supplied an unrelated filename. Never adopt it on rollback.
                        throw new UnknownOutcome();
                    }
                    $this->files[$file] ??= self::identity($file);
                }
            }
            return $metadata;
        };
        add_filter('wp_update_attachment_metadata', $track, PHP_INT_MIN, 2);
        try {
            wp_update_attachment_metadata($id, wp_generate_attachment_metadata($id, $path));
        } finally {
            remove_filter('wp_update_attachment_metadata', $track, PHP_INT_MIN);
        }
    }

    public function owns(string $path): bool
    {
        $directory = dirname($path);
        return isset($this->files[$path], $this->directories[$directory])
            && self::same($directory, $this->directories[$directory], true)
            && self::same($path, $this->files[$path]);
    }

    public function cleanupTemps(): bool
    {
        foreach ($this->temps as $path => $identity) {
            if (self::same($path, $identity)) {
                @unlink($path); // Delete only the inode we checked, without a path-rewriting filter.
            }
            clearstatcache(true, $path);
            if (!file_exists($path) && !is_link($path)) {
                unset($this->temps[$path]);
            }
        }
        return !$this->temps;
    }

    public function rollback(): bool
    {
        $ok = true;
        foreach ($this->files as $file => $identity) {
            $directory = dirname($file);
            if (self::same($directory, $this->directories[$directory], true) && self::same($file, $identity)) {
                if (!@unlink($file)) {
                    $ok = false;
                }
            } else {
                $ok = false;
            }
        }
        foreach ($this->directories as $path => $identity) {
            if (!self::same($path, $identity, true) || !@rmdir($path)) {
                $ok = false; // Never glob or recursively remove unknown files.
            }
        }
        // Also run on shutdown, when there may be no response for the operator.
        $temps = $this->cleanupTemps();
        if (!$ok || !$temps) {
            error_log(sprintf('%s database rolled back, incomplete cleanup for gydt-%s (%s). Check %s.',
                MediaReview::reference($this->sampleId), $this->sampleId, implode(', ', array_keys($this->types)) ?: 'reservation',
                implode(' and ', array_filter([$ok ? '' : 'reserved uploads', $temps ? '' : 'temporary files']))));
        }
        return $ok && $temps;
    }
}
