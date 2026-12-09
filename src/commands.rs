use crate::Env;
use std::io;

mod gather;
mod install;
mod list;
mod uninstall;

pub trait Command {
    fn execute<O, E>(self, env: &mut Env<O, E>) -> anyhow::Result<()>
    where
        O: io::Write,
        E: io::Write;
}

#[cfg(test)]
pub mod tests {
    use std::fmt::Write;
    use std::path::{Path, PathBuf};
    use std::{fs, io};
    use tempfile::{TempDir, tempdir};

    pub fn create_dirs() -> Dirs {
        let root = tempdir().unwrap();
        let source = root.path().join("source");
        let target = root.path().join("target");

        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&target).unwrap();

        Dirs {
            root,
            source,
            target,
        }
    }

    pub fn create_file(base: &Path, path: &str, contents: &str) -> Result<PathBuf, io::Error> {
        let mut file = base.to_owned();
        for part in path.split('/') {
            file = file.join(part);
        }

        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(&file, contents)?;
        file.canonicalize()
    }

    pub struct Dirs {
        pub root: TempDir,
        pub source: PathBuf,
        pub target: PathBuf,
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
            for entry in fs::read_dir(dir).unwrap() {
                let entry = entry.unwrap();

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
                            .and_then(|p| p.canonicalize())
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
}
