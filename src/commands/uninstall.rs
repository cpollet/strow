use crate::Env;
use crate::cli::Uninstall;
use crate::domain::resolve_packages;
use anyhow::Context;
use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::{fs, io};

impl Uninstall {
    pub fn execute<O, E>(&self, env: &mut Env<O, E>) -> anyhow::Result<()>
    where
        O: io::Write,
        E: io::Write,
    {
        let source = self.source.resolve_dir(env)?;
        let target = self.target.resolve_dir(env)?;

        for package in resolve_packages(&self.packages, &source)? {
            writeln!(
                env.stdout,
                "Uninstalling {}...",
                package.file_name().expect("Filename exists").display()
            )?;
            Self::uninstall_dir(&package, target.clone(), env)?;
        }

        Ok(())
    }

    fn uninstall_dir<S, O, E>(
        source: S,
        mut target: PathBuf,
        env: &mut Env<O, E>,
    ) -> anyhow::Result<()>
    where
        S: AsRef<Path> + Debug,
        O: io::Write,
        E: io::Write,
        E: io::Write,
    {
        for entry in fs::read_dir(&source)
            .with_context(|| format!("Failed to read source {}", source.as_ref().display()))?
        {
            match entry {
                Ok(entry) => {
                    let source = entry.path();
                    target.push(source.file_name().expect("Filename exists"));

                    if target.exists() {
                        if source.is_dir() && target.is_dir() {
                            Self::uninstall_dir(&source, target.clone(), env)?;
                        } else if let Ok(symlink) = target.read_link()
                            && symlink == source
                        {
                            fs::remove_file(&target).with_context(|| {
                                format!("Failed to remove {}", target.display())
                            })?;
                            writeln!(
                                env.stdout,
                                "{} -> {} removed",
                                target.display(),
                                source.display()
                            )?;
                        } else {
                            writeln!(
                                env.stdout,
                                "{} is not a symlink to {}",
                                target.display(),
                                source.display()
                            )?;
                        }
                    }
                }
                Err(e) => {
                    writeln!(env.stderr, "Error while reading directory: {e}")?;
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
            write!(env.stdout, "Removed {}", target.display())?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use crate::Env;
    use crate::cli::{Install, Uninstall};
    use crate::commands::tests::create_file;
    use crate::domain::{Source, Target};
    use std::fs;
    use tempfile::{TempDir, tempdir};

    fn install(srcdir: &TempDir, targetdir: &TempDir, path: &str) {
        let package = path.split('/').next().unwrap();
        let _pkgfile = create_file(srcdir, path, "file content").unwrap();

        let source = Source::from(srcdir);
        let target = Target::from(targetdir);

        Install {
            source,
            target,
            packages: vec![package.into()],
        }
        .execute(&mut Env::empty())
        .unwrap();
    }

    #[test]
    fn test_uninstall_deletes_symlinks() {
        let srcdir = tempdir().unwrap();
        let targetdir = tempdir().unwrap();
        install(&srcdir, &targetdir, "package/package.conf");

        let source = Source::from(&srcdir);
        let target = Target::from(&targetdir);

        Uninstall {
            source,
            target,
            packages: vec!["package".into()],
        }
        .execute(&mut Env::empty())
        .unwrap();

        let targetfile = targetdir.path().join("package.conf");
        assert!(!targetfile.exists());
    }

    #[test]
    fn test_uninstall_deletes_nested_symlinks_and_empty_directories() {
        let srcdir = tempdir().unwrap();
        let targetdir = tempdir().unwrap();
        install(&srcdir, &targetdir, "package/nested/package.conf");

        let source = Source::from(&srcdir);
        let target = Target::from(&targetdir);

        Uninstall {
            source,
            target,
            packages: vec!["package".into()],
        }
        .execute(&mut Env::empty())
        .unwrap();

        assert!(
            !targetdir
                .path()
                .join("nested")
                .join("package.conf")
                .exists()
        );
        assert!(!targetdir.path().join("nested").exists());
    }

    #[test]
    fn test_uninstall_deletes_nested_symlinks_but_not_non_empty_directories() {
        let srcdir = tempdir().unwrap();
        let targetdir = tempdir().unwrap();
        install(&srcdir, &targetdir, "package1/nested/package1.conf");
        install(&srcdir, &targetdir, "package2/nested/package2.conf");

        let source = Source::from(&srcdir);
        let target = Target::from(&targetdir);

        Uninstall {
            source,
            target,
            packages: vec!["package1".into()],
        }
        .execute(&mut Env::empty())
        .unwrap();

        assert!(
            !targetdir
                .path()
                .join("nested")
                .join("package1.conf")
                .exists()
        );
        assert!(
            targetdir
                .path()
                .join("nested")
                .join("package2.conf")
                .exists()
        );
    }

    #[test]
    fn test_uninstall_keeps_non_symlinks() {
        let srcdir = tempdir().unwrap();
        let pkgfile = create_file(&srcdir, "package/package.conf", "file content").unwrap();

        let targetdir = tempdir().unwrap();
        let targetfile = targetdir.path().join("package.conf");

        fs::write(&targetfile, "existing content").unwrap();

        let source = Source::from(&srcdir);
        let target = Target::from(&targetdir);

        let mut env = Env::empty();
        Uninstall {
            source,
            target,
            packages: vec!["package".into()],
        }
        .execute(&mut env)
        .unwrap();

        assert_eq!(fs::read_to_string(&targetfile).unwrap(), "existing content");
        let stdout = env.stdout_as_str();
        let expected = format!(
            "{} is not a symlink to {}\n",
            targetfile.display(),
            pkgfile.canonicalize().unwrap().display()
        );
        assert!(
            stdout.contains(&expected),
            "Expected: {expected}\nIn:\n{stdout}"
        );
    }
}
