use crate::filesystem::{Filesystem, Object};
use std::path::{Path, PathBuf};

pub struct NoopFilesystem;

impl Filesystem for NoopFilesystem {
    fn exists(&self, _path: &Path) -> bool {
        true
    }

    fn is_dir(&self, _path: &Path) -> bool {
        true
    }

    fn is_empty(&self, _path: &Path) -> bool {
        true
    }

    fn is_file(&self, _path: &Path) -> bool {
        false
    }

    fn is_symlink(&self, _path: &Path) -> bool {
        false
    }

    fn are_same(&self, _a: &Path, _b: &Path) -> bool {
        false
    }

    fn read_dir(&self, _path: &Path) -> anyhow::Result<Vec<Object>> {
        Ok(Vec::default())
    }

    fn read_file(&self, _path: &Path) -> anyhow::Result<String> {
        Ok(String::new())
    }

    fn read_link(&self, path: &Path) -> anyhow::Result<PathBuf> {
        Ok(path.to_path_buf())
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
mod tests {
    use super::*;

    #[test]
    fn test_exists() {
        let fs = NoopFilesystem;
        let res = fs.exists(Path::new("/path/to/something"));
        assert!(res);
    }
    #[test]
    fn test_is_dir() {
        let fs = NoopFilesystem;
        let res = fs.is_dir(Path::new("/path/to/something"));
        assert!(res);
    }

    #[test]
    fn test_read_dir() {
        let fs = NoopFilesystem;
        let res = fs.read_dir(Path::new("/path/to/something")).unwrap();
        assert_eq!(res.len(), 0);
    }

    #[test]
    fn test_read_link() {
        let fs = NoopFilesystem;
        let res = fs.read_link(Path::new("/path/to/something")).unwrap();
        assert_eq!(res, Path::new("/path/to/something").to_path_buf());
    }

    #[test]
    fn test_create_dir() {
        let mut fs = NoopFilesystem;
        fs.create_dir(Path::new("/path/to/something")).unwrap();
    }

    #[test]
    fn test_create_symlink() {
        let mut fs = NoopFilesystem;
        fs.create_symlink(
            Path::new("/path/to/something"),
            Path::new("/path/to/something"),
        )
        .unwrap();
    }

    #[test]
    fn test_remove_file() {
        let mut fs = NoopFilesystem;
        fs.remove_file(Path::new("/path/to/something")).unwrap();
    }

    #[test]
    fn test_remove_dir() {
        let mut fs = NoopFilesystem;
        fs.remove_dir(Path::new("/path/to/something")).unwrap();
    }

    #[test]
    fn test_rename() {
        let mut fs = NoopFilesystem;
        fs.rename(
            Path::new("/path/to/something"),
            Path::new("/path/to/something"),
        )
        .unwrap();
    }
}
