use crate::Env;
use crate::cli::Install;
use crate::domain::resolve_packages;
use anyhow::Context;
use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::{fs, io, os};

impl Install {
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
                "Installing {}...",
                package.file_name().expect("Filename exists").display()
            )?;
            Self::install_dir(&package, target.clone(), env)?;
        }

        Ok(())
    }

    fn install_dir<S, O, E>(
        source: S,
        mut target: PathBuf,
        env: &mut Env<O, E>,
    ) -> anyhow::Result<()>
    where
        S: AsRef<Path> + Debug,
        O: io::Write,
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
                            Self::install_dir(&source, target.clone(), env)?;
                        } else if let Ok(symlink) = target.read_link()
                            && symlink == source
                        {
                            writeln!(
                                env.stdout,
                                "{} -> {} already exists",
                                target.display(),
                                source.display(),
                            )?;
                        } else {
                            writeln!(env.stdout, "{} already exists", target.display())?;
                        }
                    } else {
                        if source.is_dir() {
                            fs::create_dir(&target)
                                .context(format!("Failed to create {}", source.display()))?;
                            Self::install_dir(&source, target.clone(), env)?;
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
                            writeln!(
                                env.stdout,
                                "{} -> {} created",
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
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::Env;
    use crate::cli::Install;
    use crate::commands::tests::create_file;
    use crate::domain::{Source, Target};
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_install_creates_symlinks() {
        let srcdir = tempdir().unwrap();
        let pkgfile = create_file(&srcdir, "package/package.conf", "package.conf content").unwrap();

        let targetdir = tempdir().unwrap();

        let source = Source::from(&srcdir);
        let target = Target::from(&targetdir);

        Install {
            source,
            target,
            packages: vec!["package".into()],
        }
        .execute(&mut Env::empty())
        .unwrap();

        let targetfile = targetdir.path().join("package.conf");
        assert!(targetfile.is_symlink());
        assert_eq!(
            targetfile
                .read_link()
                .and_then(|p| p.canonicalize())
                .unwrap(),
            pkgfile
        );
    }

    #[test]
    fn test_install_skips_existing_files() {
        let srcdir = tempdir().unwrap();
        let _pkgfile =
            create_file(&srcdir, "package/package.conf", "package.conf contents").unwrap();

        let targetdir = tempdir().unwrap();
        let _targetfile =
            create_file(&targetdir, "package.conf", "existing file contents").unwrap();

        let source = Source::from(&srcdir);
        let target = Target::from(&targetdir);

        let mut env = Env::empty();

        Install {
            source,
            target,
            packages: vec!["package".into()],
        }
        .execute(&mut env)
        .unwrap();

        let targetfile = targetdir.path().join("package.conf");
        assert!(!targetfile.is_symlink());
        assert_eq!(
            fs::read_to_string(&targetfile).unwrap(),
            "existing file contents"
        );
        let stdout = env.stdout_as_str();
        let expected = format!("{} already exists\n", targetfile.display());
        assert!(
            stdout.contains(&expected),
            "Expected:{expected}\nIn:\n{stdout}"
        );
    }

    #[test]
    fn test_install_create_nested_dirs() {
        let srcdir = tempdir().unwrap();
        let pkgfile = create_file(
            &srcdir,
            "package/nested/package.conf",
            "package.conf contents",
        )
        .unwrap();

        let targetdir = tempdir().unwrap();

        let source = Source::from(&srcdir);
        let target = Target::from(&targetdir);

        Install {
            source,
            target,
            packages: vec!["package".into()],
        }
        .execute(&mut Env::empty())
        .unwrap();

        let targetfile = targetdir.path().join("nested").join("package.conf");
        assert!(targetfile.is_symlink());
        assert_eq!(
            targetfile
                .read_link()
                .and_then(|p| p.canonicalize())
                .unwrap(),
            pkgfile.canonicalize().unwrap()
        );
    }

    #[test]
    fn test_install_create_symlinks_in_existing_nested_dirs() {
        let srcdir = tempdir().unwrap();
        let pkgfile = create_file(
            &srcdir,
            "package/nested/package.conf",
            "package.conf contents",
        )
        .unwrap();

        let targetdir = tempdir().unwrap();
        fs::create_dir_all(targetdir.path().join("nested")).unwrap();

        let source = Source::from(&srcdir);
        let target = Target::from(&targetdir);

        Install {
            source,
            target,
            packages: vec!["package".into()],
        }
        .execute(&mut Env::empty())
        .unwrap();

        let targetfile = targetdir.path().join("nested").join("package.conf");
        assert!(targetfile.is_symlink());
        assert_eq!(
            targetfile
                .read_link()
                .and_then(|p| p.canonicalize())
                .unwrap(),
            pkgfile.canonicalize().unwrap()
        );
    }

    #[test]
    fn test_install_reports_existing_symlinks() {
        let srcdir = tempdir().unwrap();
        let pkgfile =
            create_file(&srcdir, "package/package.conf", "package.conf contents").unwrap();

        let targetdir = tempdir().unwrap();

        let source = Source::from(&srcdir);
        let target = Target::from(&targetdir);

        Install {
            source: source.clone(),
            target: target.clone(),
            packages: vec!["package".into()],
        }
        .execute(&mut Env::empty())
        .unwrap();

        let mut env = Env::empty();

        Install {
            source,
            target,
            packages: vec!["package".into()],
        }
        .execute(&mut env)
        .unwrap();

        let targetfile = targetdir.path().join("package.conf");

        assert!(targetfile.is_symlink());
        assert_eq!(
            targetfile
                .read_link()
                .and_then(|p| p.canonicalize())
                .unwrap(),
            pkgfile.canonicalize().unwrap()
        );

        let stdout = env.stdout_as_str();
        let expected = format!(
            "{} -> {} already exists\n",
            targetfile.display(),
            pkgfile.canonicalize().unwrap().display()
        );
        assert!(
            stdout.contains(&expected),
            "Expected: {expected}\nIn:\n{stdout}"
        );
    }
}
