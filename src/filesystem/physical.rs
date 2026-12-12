use crate::filesystem::{Filesystem, Object};
use anyhow::Context;
use std::path::{Path, PathBuf};
use std::{fs, os};

pub struct PhysicalFilesystem;

impl Filesystem for PhysicalFilesystem {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn read_dir(&self, path: &Path) -> anyhow::Result<Vec<Object>> {
        let mut objects = Vec::new();

        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let file_type = entry.file_type()?;

            if file_type.is_dir() {
                objects.push(Object::Directory(entry.path()));
            }

            if file_type.is_file() {
                objects.push(Object::File(entry.path()));
            }

            if file_type.is_symlink() {
                // let link = fs::read_link(entry.path())?;
                objects.push(Object::Symlink(entry.path()));
            }
        }

        Ok(objects)
    }

    fn read_link(&self, path: &Path) -> anyhow::Result<PathBuf> {
        Ok(path.read_link()?)
    }

    fn create_dir(&mut self, path: &Path) -> anyhow::Result<()> {
        Ok(fs::create_dir_all(path)?)
    }

    #[cfg(not(target_os = "windows"))]
    fn create_symlink(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        os::unix::fs::symlink(from, to).with_context(|| {
            format!(
                "Failed to create symlink {} -> {}",
                from.display(),
                to.display()
            )
        })
    }

    #[cfg(target_os = "windows")]
    fn create_symlink(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        os::windows::fs::symlink_file(&from, &to).with_context(|| {
            format!(
                "Failed to create symlink {} -> {}",
                from.display(),
                to.display()
            )
        })
    }

    fn remove_file(&mut self, path: &Path) -> anyhow::Result<()> {
        Ok(fs::remove_file(path)?)
    }

    fn remove_dir(&mut self, path: &Path) -> anyhow::Result<()> {
        Ok(fs::remove_dir_all(path)?)
    }

    fn rename(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        Ok(fs::rename(from, to)?)
    }
}
