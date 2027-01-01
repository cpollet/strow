use crate::filesystem::Object;
use std::fmt::Write;
use std::fs::DirEntry;
use std::path::{Path, PathBuf};
use std::{fs, io};
use tempfile::{TempDir, tempdir};

pub struct Dirs {
    pub root: TempDir,
    pub source: PathBuf,
    pub target: PathBuf,
}

impl Dirs {
    pub fn new() -> Self {
        let root = tempdir().unwrap();
        let source = root.path().join("source");
        let target = root.path().join("target");

        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&target).unwrap();

        Dirs {
            root,
            source: source.canonicalize().unwrap(),
            target: target.canonicalize().unwrap(),
        }
    }

    pub fn create_source_file(&self, path: &str, contents: &str) -> Result<PathBuf, io::Error> {
        let mut file = self.source.clone();
        for part in path.split('/') {
            file = file.join(part);
        }

        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(&file, contents)?;
        file.canonicalize()
    }

    pub fn create_source_dir(&self, path: &str) -> Result<PathBuf, io::Error> {
        let mut dir = self.source.clone();
        for part in path.split('/') {
            dir = dir.join(part);
        }

        fs::create_dir_all(&dir)?;
        dir.canonicalize()
    }

    pub fn create_target_file(&self, path: &str, contents: &str) -> Result<PathBuf, io::Error> {
        let mut file = self.target.clone();
        for part in path.split('/') {
            file = file.join(part);
        }

        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(&file, contents)?;
        file.canonicalize()
    }
}

pub struct Tree {
    pub root: PathBuf,
    pub tree: String,
}

impl Tree {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.canonicalize().unwrap(),
            tree: String::new(),
        }
    }

    pub fn walk(mut self, path: &Path) -> String {
        self.walk_internal(path, 0);
        self.tree
    }

    fn walk_internal(&mut self, dir: &Path, depth: usize) {
        let mut entries = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap())
            .collect::<Vec<_>>();

        entries.sort_by(|e1, e2| {
            fn to_object(entry: &DirEntry) -> Object {
                let file_type = entry.file_type().unwrap();
                if file_type.is_dir() {
                    Object::Directory(entry.path())
                } else if file_type.is_file() {
                    Object::File(entry.path())
                } else if file_type.is_symlink() {
                    Object::Symlink(entry.path())
                } else {
                    panic!("Unsupported file type");
                }
            }

            to_object(e1).cmp(&to_object(e2))
        });

        for entry in entries {
            let file_type = entry.file_type().unwrap();
            if file_type.is_dir() {
                writeln!(
                    self.tree,
                    "{}{}",
                    " ".repeat(depth),
                    entry.file_name().display()
                )
                .unwrap();

                self.walk_internal(&entry.path(), depth + 1);
            } else if file_type.is_file() {
                writeln!(
                    self.tree,
                    "{}{} : \"{}\"",
                    " ".repeat(depth),
                    entry.file_name().display(),
                    fs::read_to_string(entry.path()).unwrap()
                )
                .unwrap();
            } else if file_type.is_symlink() {
                writeln!(
                    self.tree,
                    "{spaces}{file} -> /{target}",
                    spaces = " ".repeat(depth),
                    file = entry.file_name().display(),
                    target = entry
                        .path()
                        .read_link()
                        .unwrap()
                        .strip_prefix(&self.root)
                        .unwrap()
                        .display(),
                )
                .unwrap();
            }
        }
    }
}
