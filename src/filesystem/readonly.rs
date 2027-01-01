#[cfg(test)]
use crate::filesystem::recording::Records;
use crate::filesystem::{Filesystem, Object};
use std::path::{Path, PathBuf};

pub struct ReadonlyFilesystem<F>(F)
where
    F: Filesystem;

impl<F> Filesystem for ReadonlyFilesystem<F>
where
    F: Filesystem,
{
    fn exists(&self, path: &Path) -> bool {
        self.0.exists(path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        self.0.is_dir(path)
    }

    fn is_empty(&self, path: &Path) -> bool {
        self.0.is_empty(path)
    }

    fn is_file(&self, path: &Path) -> bool {
        self.0.is_file(path)
    }

    fn is_symlink(&self, path: &Path) -> bool {
        self.0.is_symlink(path)
    }

    fn are_same(&self, a: &Path, b: &Path) -> bool {
        self.0.are_same(a, b)
    }

    fn read_dir(&self, path: &Path) -> anyhow::Result<Vec<Object>> {
        self.0.read_dir(path)
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<String> {
        self.0.read_file(path)
    }

    fn read_link(&self, path: &Path) -> anyhow::Result<PathBuf> {
        self.0.read_link(path)
    }

    fn create_dir(&mut self, _path: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn create_symlink(&mut self, _from: &Path, _to: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn create_hardlink(&mut self, _from: &Path, _to: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn copy_file(&mut self, _from: &Path, _to: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn remove_file(&mut self, _path: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn remove_dir(&mut self, _path: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn rename(&mut self, _from: &Path, _to: &Path) -> anyhow::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
impl<F> Records for ReadonlyFilesystem<F>
where
    F: Filesystem + Records,
{
    fn records<P>(&self, prefix: P) -> Vec<String>
    where
        P: AsRef<Path>,
    {
        self.0.records(prefix)
    }
}

impl<F> From<F> for ReadonlyFilesystem<F>
where
    F: Filesystem,
{
    fn from(value: F) -> Self {
        Self(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filesystem::noop::NoopFilesystem;
    use crate::filesystem::recording::RecordingFilesystem;
    use insta::assert_snapshot;

    #[test]
    fn test_exists() {
        let fs = ReadonlyFilesystem(RecordingFilesystem::from(NoopFilesystem));
        fs.exists(Path::new("/path/to/file"));
        assert_snapshot!(format!("{:#?}", fs.records("")));
    }

    #[test]
    fn test_is_dir() {
        let fs = ReadonlyFilesystem(RecordingFilesystem::from(NoopFilesystem));
        fs.is_dir(Path::new("/path/to/file"));
        assert_snapshot!(format!("{:#?}", fs.records("")));
    }

    #[test]
    fn test_read_dir() {
        let fs = ReadonlyFilesystem(RecordingFilesystem::from(NoopFilesystem));
        fs.read_dir(Path::new("/path/to/file")).unwrap();
        assert_snapshot!(format!("{:#?}", fs.records("")));
    }

    #[test]
    fn test_read_link() {
        let fs = ReadonlyFilesystem(RecordingFilesystem::from(NoopFilesystem));
        fs.read_link(Path::new("/path/to/file")).unwrap();
        assert_snapshot!(format!("{:#?}", fs.records("")));
    }

    #[test]
    fn test_create_dir() {
        let mut fs = ReadonlyFilesystem(RecordingFilesystem::from(NoopFilesystem));
        fs.create_dir(Path::new("/path/to/file")).unwrap();
        assert_snapshot!(format!("{:#?}", fs.records("")));
    }

    #[test]
    fn test_create_symlink() {
        let mut fs = ReadonlyFilesystem(RecordingFilesystem::from(NoopFilesystem));
        fs.create_symlink(Path::new("/path/to/file1"), Path::new("/path/to/file2"))
            .unwrap();
        assert_snapshot!(format!("{:#?}", fs.records("")));
    }

    #[test]
    fn test_create_hardlink() {
        let mut fs = ReadonlyFilesystem(RecordingFilesystem::from(NoopFilesystem));
        fs.create_hardlink(Path::new("/path/to/file1"), Path::new("/path/to/file2"))
            .unwrap();
        assert_snapshot!(format!("{:#?}", fs.records("")));
    }

    #[test]
    fn test_copy_file() {
        let mut fs = ReadonlyFilesystem(RecordingFilesystem::from(NoopFilesystem));
        fs.copy_file(Path::new("/path/to/file1"), Path::new("/path/to/file2"))
            .unwrap();
        assert_snapshot!(format!("{:#?}", fs.records("")));
    }

    #[test]
    fn test_remove_file() {
        let mut fs = ReadonlyFilesystem(RecordingFilesystem::from(NoopFilesystem));
        fs.remove_file(Path::new("/path/to/file")).unwrap();
        assert_snapshot!(format!("{:#?}", fs.records("")));
    }

    #[test]
    fn test_remove_dir() {
        let mut fs = ReadonlyFilesystem(RecordingFilesystem::from(NoopFilesystem));
        fs.remove_dir(Path::new("/path/to/file")).unwrap();
        assert_snapshot!(format!("{:#?}", fs.records("")));
    }

    #[test]
    fn test_rename() {
        let mut fs = ReadonlyFilesystem(RecordingFilesystem::from(NoopFilesystem));
        fs.rename(Path::new("/path/to/file1"), Path::new("/path/to/file2"))
            .unwrap();
        assert_snapshot!(format!("{:#?}", fs.records("")));
    }
}
