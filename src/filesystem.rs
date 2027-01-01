pub mod logging;
#[cfg(test)]
pub mod noop;
pub mod physical;
pub mod readonly;
#[cfg(test)]
pub mod recording;

use regex::Regex;
use std::path::{Path, PathBuf};

#[derive(Debug, Ord, PartialOrd, Eq, PartialEq, Hash)]
pub enum Object {
    Directory(PathBuf),
    File(PathBuf),
    Symlink(PathBuf),
}

impl Object {
    pub fn path(&self) -> &Path {
        match self {
            Object::Directory(path, ..) | Object::File(path, ..) | Object::Symlink(path, ..) => {
                path
            }
        }
    }

    pub fn into_path_buf(self) -> PathBuf {
        match self {
            Object::Directory(path) | Object::File(path) | Object::Symlink(path) => path,
        }
    }

    pub fn matches(&self, regex: &Regex) -> bool {
        let path = match self {
            Object::Directory(path) => {
                let mut path = path.display().to_string();
                path.push('/');
                path
            }
            Object::File(path) | Object::Symlink(path) => path.display().to_string(),
        };
        regex.is_match(&path)
    }

    pub fn matches_any(&self, regexes: &[Regex]) -> bool {
        regexes.iter().any(|r| self.matches(r))
    }
}

pub trait Filesystem {
    fn exists(&self, path: &Path) -> bool;

    fn is_dir(&self, path: &Path) -> bool;

    fn is_empty(&self, path: &Path) -> bool;

    fn is_file(&self, path: &Path) -> bool;

    fn is_symlink(&self, path: &Path) -> bool;

    fn are_same(&self, a: &Path, b: &Path) -> bool;

    fn read_dir(&self, path: &Path) -> anyhow::Result<Vec<Object>>;

    fn read_file(&self, path: &Path) -> anyhow::Result<String>;

    fn read_link(&self, path: &Path) -> anyhow::Result<PathBuf>;

    fn create_dir(&mut self, path: &Path) -> anyhow::Result<()>;

    fn create_symlink(&mut self, from: &Path, to: &Path) -> anyhow::Result<()>;

    fn create_hardlink(&mut self, from: &Path, to: &Path) -> anyhow::Result<()>;

    fn copy_file(&mut self, from: &Path, to: &Path) -> anyhow::Result<()>;

    fn remove_file(&mut self, path: &Path) -> anyhow::Result<()>;

    fn remove_dir(&mut self, path: &Path) -> anyhow::Result<()>;

    fn rename(&mut self, from: &Path, to: &Path) -> anyhow::Result<()>;
}
