use crate::cli::Install;
use crate::domain::resolve_packages;
use anyhow::Context;
use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::{fs, os};

impl Install {
    pub fn execute(&self) -> anyhow::Result<()> {
        let source = self.source.resolve_dir()?;
        let target = self.target.resolve_dir()?;

        for package in resolve_packages(&self.packages, &source)? {
            println!(
                "Installing {}...",
                package.file_name().expect("Filename exists").display()
            );
            Self::install_dir(&package, target.clone())?;
        }

        Ok(())
    }

    fn install_dir<S: AsRef<Path> + Debug>(source: S, mut target: PathBuf) -> anyhow::Result<()> {
        for entry in fs::read_dir(&source)
            .with_context(|| format!("Failed to read source {}", source.as_ref().display()))?
        {
            match entry {
                Ok(entry) => {
                    let source = entry.path();
                    target.push(source.file_name().expect("Filename exists"));

                    if target.exists() {
                        if source.is_dir() && target.is_dir() {
                            Self::install_dir(&source, target.clone())?;
                        } else if let Ok(symlink) = target.read_link()
                            && symlink == source
                        {
                            println!(
                                "{} -> {} already exists",
                                target.display(),
                                source.display(),
                            );
                        } else {
                            eprintln!("{} already exists", target.display());
                        }
                    } else {
                        if source.is_dir() {
                            fs::create_dir(&target)
                                .context(format!("Failed to create {}", source.display()))?;
                            Self::install_dir(&source, target.clone())?;
                        } else {
                            #[cfg(target_os = "windows")]
                            os::windows::fs::symlink_file(&target, &source)?;
                            #[cfg(not(target_os = "windows"))]
                            os::unix::fs::symlink(&source, &target).with_context(|| {
                                format!(
                                    "Failed to create symlink {} -> {}",
                                    target.display(),
                                    source.display()
                                )
                            })?;
                            println!("{} -> {} created", target.display(), source.display());
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Error while reading directory: {e}");
                }
            }
        }
        Ok(())
    }
}
