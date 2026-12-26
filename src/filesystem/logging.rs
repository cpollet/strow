use crate::filesystem::{Filesystem, Object};
use std::io::{Stderr, Stdout, Write, stderr, stdout};
use std::path::{Path, PathBuf};

pub struct LoggingFilesystem<F, O, E>
where
    F: Filesystem,
    O: Write,
    E: Write,
{
    inner: F,
    stdout: O,
    stderr: E,
}

impl<F, O, E> Filesystem for LoggingFilesystem<F, O, E>
where
    F: Filesystem,
    O: Write,
    E: Write,
{
    fn exists(&self, path: &Path) -> bool {
        self.inner.exists(path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        self.inner.is_dir(path)
    }

    fn is_file(&self, path: &Path) -> bool {
        self.inner.is_file(path)
    }

    fn is_symlink(&self, path: &Path) -> bool {
        self.inner.is_symlink(path)
    }

    fn are_same(&self, a: &Path, b: &Path) -> bool {
        self.inner.are_same(a, b)
    }

    fn read_dir(&self, path: &Path) -> anyhow::Result<Vec<Object>> {
        self.inner.read_dir(path)
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<String> {
        self.inner.read_file(path)
    }

    fn read_link(&self, path: &Path) -> anyhow::Result<PathBuf> {
        self.inner.read_link(path)
    }

    fn create_dir(&mut self, path: &Path) -> anyhow::Result<()> {
        writeln!(self.stdout, "create directory {}", path.display()).expect("can write to stdout");
        self.inner.create_dir(path)
    }

    fn create_symlink(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        writeln!(
            self.stdout,
            "create symlink {} -> {}",
            to.display(),
            from.display()
        )
        .expect("can write to stdout");
        self.inner.create_symlink(from, to)
    }

    fn create_hardlink(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        writeln!(
            self.stdout,
            "create hardlink {} -> {}",
            to.display(),
            from.display()
        )
        .expect("can write to stdout");
        self.inner.create_hardlink(from, to)
    }

    fn copy_file(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        writeln!(
            self.stdout,
            "create copy {} -> {}",
            from.display(),
            to.display(),
        )
        .expect("can write to stdout");
        self.inner.copy_file(from, to)
    }

    fn remove_file(&mut self, path: &Path) -> anyhow::Result<()> {
        writeln!(self.stdout, "remove file {}", path.display()).expect("can write to stdout");
        self.inner.remove_file(path)
    }

    fn remove_dir(&mut self, path: &Path) -> anyhow::Result<()> {
        writeln!(self.stdout, "remove empty directory {}", path.display())
            .expect("can write to stdout");
        self.inner.remove_dir(path)
    }

    fn rename(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        writeln!(self.stdout, "rename {} -> {}", from.display(), to.display())
            .expect("can write to stdout");
        self.inner.rename(from, to)
    }
}

impl<F> From<F> for LoggingFilesystem<F, Stdout, Stderr>
where
    F: Filesystem,
{
    fn from(value: F) -> Self {
        Self {
            inner: value,
            stdout: stdout(),
            stderr: stderr(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filesystem::noop::NoopFilesystem;
    use insta::assert_snapshot;

    #[test]
    fn test_exists() {
        let fs = LoggingFilesystem {
            inner: NoopFilesystem,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        fs.exists(Path::new("/path/to/something"));
        assert_snapshot!(str::from_utf8(fs.stdout.as_slice()).unwrap());
    }

    #[test]
    fn test_is_dir() {
        let fs = LoggingFilesystem {
            inner: NoopFilesystem,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        fs.is_dir(Path::new("/path/to/something"));
        assert_snapshot!(str::from_utf8(fs.stdout.as_slice()).unwrap());
    }

    #[test]
    fn test_read_dir() {
        let fs = LoggingFilesystem {
            inner: NoopFilesystem,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        fs.read_dir(Path::new("/path/to/something")).unwrap();
        assert_snapshot!(str::from_utf8(fs.stdout.as_slice()).unwrap());
    }

    #[test]
    fn test_read_link() {
        let fs = LoggingFilesystem {
            inner: NoopFilesystem,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        fs.read_link(Path::new("/path/to/something")).unwrap();
        assert_snapshot!(str::from_utf8(fs.stdout.as_slice()).unwrap());
    }

    #[test]
    fn test_create_dir() {
        let mut fs = LoggingFilesystem {
            inner: NoopFilesystem,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        fs.create_dir(Path::new("/path/to/something")).unwrap();
        assert_snapshot!(str::from_utf8(fs.stdout.as_slice()).unwrap());
    }

    #[test]
    fn test_create_symlink() {
        let mut fs = LoggingFilesystem {
            inner: NoopFilesystem,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        fs.create_symlink(
            Path::new("/path/to/something1"),
            Path::new("/path/to/something2"),
        )
        .unwrap();
        assert_snapshot!(str::from_utf8(fs.stdout.as_slice()).unwrap());
    }

    #[test]
    fn test_create_hardlink() {
        let mut fs = LoggingFilesystem {
            inner: NoopFilesystem,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        fs.create_hardlink(
            Path::new("/path/to/something1"),
            Path::new("/path/to/something2"),
        )
        .unwrap();
        assert_snapshot!(str::from_utf8(fs.stdout.as_slice()).unwrap());
    }

    #[test]
    fn test_create_copy() {
        let mut fs = LoggingFilesystem {
            inner: NoopFilesystem,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        fs.copy_file(
            Path::new("/path/to/something1"),
            Path::new("/path/to/something2"),
        )
        .unwrap();
        assert_snapshot!(str::from_utf8(fs.stdout.as_slice()).unwrap());
    }

    #[test]
    fn test_remove_file() {
        let mut fs = LoggingFilesystem {
            inner: NoopFilesystem,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        fs.remove_file(Path::new("/path/to/something")).unwrap();
        assert_snapshot!(str::from_utf8(fs.stdout.as_slice()).unwrap());
    }

    #[test]
    fn test_remove_dir() {
        let mut fs = LoggingFilesystem {
            inner: NoopFilesystem,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        fs.remove_dir(Path::new("/path/to/something")).unwrap();
        assert_snapshot!(str::from_utf8(fs.stdout.as_slice()).unwrap());
    }

    #[test]
    fn test_rename() {
        let mut fs = LoggingFilesystem {
            inner: NoopFilesystem,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        fs.rename(
            Path::new("/path/to/something1"),
            Path::new("/path/to/something2"),
        )
        .unwrap();
        assert_snapshot!(str::from_utf8(fs.stdout.as_slice()).unwrap());
    }
}
