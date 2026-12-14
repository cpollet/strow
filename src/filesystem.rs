pub mod logging;
#[cfg(test)]
pub mod noop;
pub mod physical;
pub mod readonly;
pub mod recording;

use std::path::{Path, PathBuf};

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
}

pub trait Filesystem {
    fn exists(&self, path: &Path) -> bool;

    fn is_dir(&self, path: &Path) -> bool;

    fn is_file(&self, path: &Path) -> bool;

    fn is_symlink(&self, path: &Path) -> bool;

    fn read_dir(&self, path: &Path) -> anyhow::Result<Vec<Object>>;

    fn read_file(&self, path: &Path) -> anyhow::Result<String>;

    fn read_link(&self, path: &Path) -> anyhow::Result<PathBuf>;

    fn create_dir(&mut self, path: &Path) -> anyhow::Result<()>;

    fn create_symlink(&mut self, from: &Path, to: &Path) -> anyhow::Result<()>;

    fn remove_file(&mut self, path: &Path) -> anyhow::Result<()>;

    fn remove_dir(&mut self, path: &Path) -> anyhow::Result<()>;

    fn rename(&mut self, from: &Path, to: &Path) -> anyhow::Result<()>;
}
