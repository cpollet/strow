use crate::filesystem::{Filesystem, Object};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::{fs, os};

pub struct PhysicalFilesystem;

impl Filesystem for PhysicalFilesystem {
    fn exists(&self, path: &Path) -> bool {
        path.is_symlink() || path.exists()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir() && !path.is_symlink()
    }

    fn is_empty(&self, path: &Path) -> bool {
        self.is_dir(path) && self.read_dir(path).is_ok_and(|d| d.is_empty())
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file() && !path.is_symlink()
    }

    fn is_symlink(&self, path: &Path) -> bool {
        path.is_symlink()
    }

    fn are_same(&self, a: &Path, b: &Path) -> bool {
        fn same_len(a: &Path, b: &Path) -> anyhow::Result<bool> {
            Ok(a.metadata().map(|m| m.len())? == b.metadata().map(|m| m.len())?)
        }

        fn same_content(a: &Path, b: &Path) -> anyhow::Result<bool> {
            let f1 = BufReader::new(File::open(a)?);
            let f2 = BufReader::new(File::open(b)?);
            for (b1, b2) in f1.bytes().zip(f2.bytes()) {
                if b1? != b2? {
                    return Ok(false);
                }
            }
            Ok(true)
        }

        self.read_link(a).is_ok_and(|a| a == b)
            || same_len(a, b).unwrap_or_default() && same_content(a, b).unwrap_or_default()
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

        objects.sort();

        Ok(objects)
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<String> {
        Ok(fs::read_to_string(path)?)
    }

    fn read_link(&self, path: &Path) -> anyhow::Result<PathBuf> {
        Ok(path.read_link()?)
    }

    fn create_dir(&mut self, path: &Path) -> anyhow::Result<()> {
        Ok(fs::create_dir_all(path)?)
    }

    #[cfg(not(target_os = "windows"))]
    fn create_symlink(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        Ok(os::unix::fs::symlink(from, to)?)
    }

    #[cfg(target_os = "windows")]
    fn create_symlink(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        Ok(os::windows::fs::symlink_file(&from, &to)?)
    }

    fn create_hardlink(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        Ok(fs::hard_link(from, to)?)
    }

    fn copy_file(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        Ok(fs::copy(from, to).map(|_| ())?)
    }

    fn remove_file(&mut self, path: &Path) -> anyhow::Result<()> {
        Ok(fs::remove_file(path)?)
    }

    fn remove_dir(&mut self, path: &Path) -> anyhow::Result<()> {
        Ok(fs::remove_dir(path)?)
    }

    fn rename(&mut self, from: &Path, to: &Path) -> anyhow::Result<()> {
        Ok(fs::rename(from, to)?)
    }
}
