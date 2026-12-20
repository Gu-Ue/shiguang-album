"""Version-bound, read-only comparisons for one import run."""
from collections import defaultdict
import re
import file_versions as fv


class CopyIndex:
    def __init__(self, root, files):
        self.root = root.resolve()
        self.sizes = defaultdict(list)
        for path, stat in files:
            self.sizes[stat.st_size].append(path)
        self.verified = {}

    def snapshot(self, path):
        if not path.is_relative_to(self.root) or path.resolve(strict=True) != path:
            raise ValueError('已有文件路径不安全')
        stat = path.lstat()
        version = fv.version(path.relative_to(self.root).as_posix(), stat)
        if not version or stat.st_nlink != 1:
            raise ValueError('无法核实已有文件身份')
        return version, [stat.st_size, stat.st_mtime_ns]

    def unchanged(self, prior, generation, size):
        # A MediaStore row can be replaced within one second. Old cache records
        # without both identities must go through content verification once.
        if not prior or not generation or generation != prior.get('generation'):
            return False
        if not re.fullmatch('[a-f0-9]{64}', prior.get('sha256') or ''):
            return False
        try:
            path = self.root / prior['target']
            version, stamp = self.snapshot(path)
            return stamp[0] == size and version == prior.get('version') and stamp == prior.get('stat')
        except (OSError, KeyError, ValueError, TypeError):
            return False

    def find(self, size, digest):
        for path in self.sizes[size]:
            try:
                version, stamp = self.snapshot(path)
            except FileNotFoundError:
                continue
            if stamp[0] != size:
                continue
            cached = self.verified.get(path)
            if not cached or cached[0] != version:
                key = path.relative_to(self.root).as_posix()
                with fv.Pin(path, key, version, modify=False) as pin:
                    cached = (version, pin.digest())
                self.verified[path] = cached
            if cached[1] == digest:
                return path, version
        return None, None

    def check_download(self, temporary, target, size, digest):
        # The staging directory is on the album volume. Verify once using the
        # destination key, then require the same file identity after rename.
        key = target.relative_to(self.root).as_posix()
        stat = temporary.lstat()
        version = fv.version(key, stat)
        with fv.Pin(temporary, key, version, modify=False) as pin:
            if stat.st_size != size or pin.digest() != digest:
                raise IOError('传输校验不通过')
        return version

    def record(self, path, digest, generation, matched_version, added=False):
        version, stamp = self.snapshot(path)
        if matched_version != version:
            raise ValueError('核对期间文件发生变化')
        if added:
            self.sizes[stamp[0]].append(path)
            self.verified[path] = version, digest
        elif self.verified.get(path) != (version, digest):
            raise ValueError('核对期间已有文件发生变化')
        return dict(target=path.relative_to(self.root).as_posix(), version=version, stat=stamp,
                    sha256=digest, generation=generation)
