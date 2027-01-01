use crate::filesystem::{Filesystem, Object};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

pub trait Records {
    fn records<P>(&self, prefix: P) -> Vec<String>
    where
        P: AsRef<Path>;
}

pub struct RecordingFilesystem<F>
where
    F: Filesystem,
{
    inner: F,
    records: RefCell<Vec<Record>>,
}

impl<F> Records for RecordingFilesystem<F>
where
    F: Filesystem,
{
    #[allow(clippy::too_many_lines)]
    fn records<P>(&self, prefix: P) -> Vec<String>
    where
        P: AsRef<Path>,
    {
        let prefix = prefix.as_ref();
        self.records
            .borrow()
            .iter()
            .map(|a| match a {
                Record::CreateDir(path) => {
                    format!(
                        "mkdir -p {}",
                        path.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display()
                    )
                }
                Record::ReadDir(path) => {
                    format!(
                        "ls {}",
                        path.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display()
                    )
                }
                Record::ReadFile(path) => {
                    format!(
                        "cat {}",
                        path.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display()
                    )
                }
                Record::ReadLink(path) => {
                    format!(
                        "ls -l {}",
                        path.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display()
                    )
                }
                Record::IsDir(path) => {
                    format!(
                        "test -d {}",
                        path.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display()
                    )
                }
                Record::IsFile(path) => {
                    format!(
                        "test -f {}",
                        path.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display()
                    )
                }
                Record::IsSymlink(path) => {
                    format!(
                        "test -L {}",
                        path.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display()
                    )
                }
                Record::AreSame(a, b) => {
                    format!(
                        "cmp {} {}",
                        a.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display(),
                        b.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display()
                    )
                }
                Record::CreateSymlink(from, to) => {
                    format!(
                        "ln -s {} {}",
                        from.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display(),
                        to.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display(),
                    )
                }
                Record::CreateHardlink(from, to) => {
                    format!(
                        "ln {} {}",
                        from.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display(),
                        to.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display(),
                    )
                }
                Record::CopyFile(from, to) => {
                    format!(
                        "cp {} {}",
                        from.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display(),
                        to.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display(),
                    )
                }
                Record::RemoveFile(path) => {
                    format!(
                        "rm {}",
                        path.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display()
                    )
                }
                Record::RemoveDir(path) => {
                    format!(
                        "rmdir {}",
                        path.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display()
                    )
                }
                Record::Exists(path) => {
                    format!(
                        "test -e {}",
                        path.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display()
                    )
                }
                Record::Rename(from, to) => {
                    format!(
                        "mv {} {}",
                        from.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display(),
                        to.strip_prefix(prefix)
                            .expect("path must start with prefix")
                            .display()
                    )
                }
            })
            .collect()
    }
}

impl<F> Filesystem for RecordingFilesystem<F>
where
    F: Filesystem,
{
    fn exists(&self, path: &Path) -> bool {
        self.records
            .borrow_mut()
            .push(Record::Exists(path.to_owned()));
        self.inner.exists(path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        self.records
            .borrow_mut()
            .push(Record::IsDir(path.to_path_buf()));
        self.inner.is_dir(path)
    }

    fn is_empty(&self, path: &Path) -> bool {
        self.is_dir(path) && self.read_dir(path).is_ok_and(|d| d.is_empty())
    }

    fn is_file(&self, path: &Path) -> bool {
        self.records
            .borrow_mut()
            .push(Record::IsFile(path.to_path_buf()));
        self.inner.is_file(path)
    }

    fn is_symlink(&self, path: &Path) -> bool {
        self.records
            .borrow_mut()
            .push(Record::IsSymlink(path.to_path_buf()));
        self.inner.is_symlink(path)
    }

    fn are_same(&self, a: &Path, b: &Path) -> bool {
        self.records
            .borrow_mut()
            .push(Record::AreSame(a.to_path_buf(), b.to_path_buf()));
        self.inner.are_same(a, b)
    }

    fn read_dir(&self, path: &Path) -> anyhow::Result<Vec<Object>> {
        self.records
            .borrow_mut()
            .push(Record::ReadDir(path.to_path_buf()));
        self.inner.read_dir(path)
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<String> {
        self.records
            .borrow_mut()
            .push(Record::ReadFile(path.to_path_buf()));
        self.inner.read_file(path)
    }

    fn read_link(&self, path: &Path) -> anyhow::Result<PathBuf> {
        self.records
            .borrow_mut()
            .push(Record::ReadLink(path.to_path_buf()));
        self.inner.read_link(path)
    }

    fn create_dir(&mut self, path: &Path) -> anyhow::Result<()> {
        self.records
            .borrow_mut()
            .push(Record::CreateDir(path.to_path_buf()));
        self.inner.create_dir(path)
    }

    fn create_symlink(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        self.records
            .borrow_mut()
            .push(Record::CreateSymlink(from.to_path_buf(), to.to_path_buf()));
        self.inner.create_symlink(from, to)
    }

    fn create_hardlink(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        self.records
            .borrow_mut()
            .push(Record::CreateHardlink(from.to_path_buf(), to.to_path_buf()));
        self.inner.create_hardlink(from, to)
    }

    fn copy_file(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        self.records
            .borrow_mut()
            .push(Record::CopyFile(from.to_path_buf(), to.to_path_buf()));
        self.inner.copy_file(from, to)
    }

    fn remove_file(&mut self, path: &Path) -> anyhow::Result<()> {
        self.records
            .borrow_mut()
            .push(Record::RemoveFile(path.to_path_buf()));
        self.inner.remove_file(path)
    }

    fn remove_dir(&mut self, path: &Path) -> anyhow::Result<()> {
        self.records
            .borrow_mut()
            .push(Record::RemoveDir(path.to_path_buf()));
        self.inner.remove_dir(path)
    }

    fn rename(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        self.records
            .borrow_mut()
            .push(Record::Rename(from.to_path_buf(), to.to_path_buf()));
        self.inner.rename(from, to)
    }
}

impl<F> From<F> for RecordingFilesystem<F>
where
    F: Filesystem,
{
    fn from(inner: F) -> Self {
        Self {
            inner,
            records: RefCell::new(Vec::new()),
        }
    }
}

#[derive(Debug)]
pub enum Record {
    Exists(PathBuf),
    CreateDir(PathBuf),
    ReadDir(PathBuf),
    ReadFile(PathBuf),
    ReadLink(PathBuf),
    IsDir(PathBuf),
    IsFile(PathBuf),
    IsSymlink(PathBuf),
    AreSame(PathBuf, PathBuf),
    CreateSymlink(PathBuf, PathBuf),
    CreateHardlink(PathBuf, PathBuf),
    CopyFile(PathBuf, PathBuf),
    RemoveFile(PathBuf),
    RemoveDir(PathBuf),
    Rename(PathBuf, PathBuf),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filesystem::noop::NoopFilesystem;
    use insta::assert_snapshot;

    #[test]
    fn test_records() {
        let mut fs = RecordingFilesystem::from(NoopFilesystem);

        fs.exists(Path::new("path"));
        fs.is_dir(Path::new("path"));
        fs.is_empty(Path::new("path"));
        fs.is_file(Path::new("path"));
        fs.is_symlink(Path::new("path"));
        fs.are_same(Path::new("a"), Path::new("b"));
        let _ = fs.read_dir(Path::new("path"));
        let _ = fs.read_file(Path::new("path"));
        let _ = fs.read_link(Path::new("path"));
        let _ = fs.create_dir(Path::new("path"));
        let _ = fs.create_symlink(Path::new("from"), Path::new("to"));
        let _ = fs.create_hardlink(Path::new("from"), Path::new("to"));
        let _ = fs.copy_file(Path::new("from"), Path::new("to"));
        let _ = fs.remove_file(Path::new("path"));
        let _ = fs.remove_dir(Path::new("path"));
        let _ = fs.rename(Path::new("from"), Path::new("to"));

        assert_snapshot!(format!("{:#?}", fs.records("")));
    }
}
