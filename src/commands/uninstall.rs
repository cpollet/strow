use crate::cli::Uninstall;
use crate::domain::resolve_packages;
use anyhow::Context;
use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};

impl Uninstall {
    pub fn execute(&self) -> anyhow::Result<()> {
        let source = self.source.resolve_dir()?;
        let target = self.target.resolve_dir()?;

        for package in resolve_packages(&self.packages, &source)? {
            println!(
                "Uninstalling {}...",
                package.file_name().expect("Filename exists").display()
            );
            Self::uninstall_dir(&package, target.clone())?;
        }

        Ok(())
    }

    fn uninstall_dir<S: AsRef<Path> + Debug>(source: S, mut target: PathBuf) -> anyhow::Result<()> {
        for entry in fs::read_dir(&source)
            .with_context(|| format!("Failed to read source {}", source.as_ref().display()))?
        {
            match entry {
                Ok(entry) => {
                    let source = entry.path();
                    target.push(source.file_name().expect("Filename exists"));

                    if target.exists() {
                        if source.is_dir() && target.is_dir() {
                            Self::uninstall_dir(&source, target.clone())?;
                        } else if let Ok(symlink) = target.read_link()
                            && symlink == source
                        {
                            fs::remove_file(&target).with_context(|| {
                                format!("Failed to remove {}", target.display())
                            })?;
                            println!("{} -> {} removed", target.display(), source.display());
                        } else {
                            eprintln!(
                                "{} is not a symlink to {}",
                                target.display(),
                                source.display()
                            );
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Error while reading directory: {e}");
                }
            }
        }

        if target.is_dir()
            && fs::read_dir(&target)
                .with_context(|| format!("Failed to read target {}", target.display()))?
                .next()
                .is_none()
        {
            fs::remove_dir(&target)
                .with_context(|| format!("Failed to remove {}", target.display()))?;
            println!("Removed {}", target.display());
        }

        Ok(())
    }
}
