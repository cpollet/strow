use crate::Env;
use crate::cli::Install;
use crate::commands::Command;
use crate::domain::{ResolveDir, resolve_packages};
use anyhow::Context;
use std::fmt::Debug;
use std::path::Path;
use std::{fs, io, os};

impl Command for Install {
    fn execute<O, E>(self, env: &mut Env<O, E>) -> anyhow::Result<()>
    where
        O: io::Write,
        E: io::Write,
    {
        let source = self.source.as_ref().resolve_dir(env)?;
        let target = self.target.as_ref().resolve_dir(env)?;

        for package in resolve_packages(&self.packages, &source)? {
            writeln!(
                env.stdout,
                "Installing {}...",
                package.file_name().expect("Filename exists").display()
            )?;
            Self::install_dir(&package, &target, env)?;
        }

        Ok(())
    }
}

impl Install {
    fn install_dir<S, O, E>(source: S, target: &Path, env: &mut Env<O, E>) -> anyhow::Result<()>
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
                    let mut target = target.to_path_buf();
                    target.push(source.file_name().expect("Filename exists"));

                    if target.exists() {
                        if source.is_dir() && target.is_dir() {
                            Self::install_dir(&source, &target, env)?;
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
                            writeln!(env.stderr, "{} already exists", target.display())?;
                        }
                    } else {
                        if source.is_dir() {
                            fs::create_dir(&target)
                                .context(format!("Failed to create {}", source.display()))?;
                            Self::install_dir(&source, &target, env)?;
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
    use super::*;
    use crate::commands::tests::{Tree, create_dirs, create_file};
    use crate::domain::{Source, Target};
    use insta::assert_snapshot;

    #[test]
    fn test_install_creates_symlink() {
        let root = create_dirs();

        create_file(&root.source, "package/package.conf", "package.conf content").unwrap();

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut env = Env::empty();
        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env)
        .unwrap();

        assert_snapshot!(format!(
            "{}\n{}\n{}",
            env.stdout_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            env.stderr_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            Tree::new(root.root.path()).walk(root.root.path())
        ));
    }

    #[test]
    fn test_install_creates_symlinks() {
        let root = create_dirs();

        create_file(
            &root.source,
            "package/package1.conf",
            "package1.conf content",
        )
        .unwrap();
        create_file(
            &root.source,
            "package/package2.conf",
            "package2.conf content",
        )
        .unwrap();

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut env = Env::empty();
        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env)
        .unwrap();

        assert_snapshot!(format!(
            "{}\n{}\n{}",
            env.stdout_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            env.stderr_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            Tree::new(root.root.path()).walk(root.root.path())
        ));
    }

    #[test]
    fn test_install_skips_existing_files() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/package.conf",
            "package.conf contents",
        )
        .unwrap();
        create_file(&root.target, "package.conf", "existing file contents").unwrap();

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut env = Env::empty();
        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env)
        .unwrap();

        assert_snapshot!(format!(
            "{}\n{}\n{}",
            env.stdout_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            env.stderr_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            Tree::new(root.root.path()).walk(root.root.path())
        ));
    }

    #[test]
    fn test_install_creates_nested_dir() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/nested/package.conf",
            "package.conf contents",
        )
        .unwrap();

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut env = Env::empty();
        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env)
        .unwrap();

        assert_snapshot!(format!(
            "{}\n{}\n{}",
            env.stdout_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            env.stderr_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            Tree::new(root.root.path()).walk(root.root.path())
        ));
    }

    #[test]
    fn test_install_creates_symlink_in_existing_nested_dir() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/nested/package.conf",
            "package.conf contents",
        )
        .unwrap();

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut env = Env::empty();
        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env)
        .unwrap();

        assert_snapshot!(format!(
            "{}\n{}\n{}",
            env.stdout_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            env.stderr_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            Tree::new(root.root.path()).walk(root.root.path())
        ));
    }

    #[test]
    fn test_install_reports_existing_symlink() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/package.conf",
            "package.conf contents",
        )
        .unwrap();

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        Install {
            source: Some(source.clone()),
            target: Some(target.clone()),
            packages: vec!["package".into()],
        }
        .execute(&mut Env::empty())
        .unwrap();

        let mut env = Env::empty();
        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env)
        .unwrap();

        assert_snapshot!(format!(
            "{}\n{}\n{}",
            env.stdout_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            env.stderr_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            Tree::new(root.root.path()).walk(root.root.path())
        ));
    }
}
