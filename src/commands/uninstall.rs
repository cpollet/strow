use crate::Env;
use crate::cli::Uninstall;
use crate::commands::Command;
use crate::domain::{ResolveDir, resolve_packages};
use anyhow::Context;
use std::fmt::Debug;
use std::path::Path;
use std::{fs, io};

impl Command for Uninstall {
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
                "Uninstalling {}...",
                package.file_name().expect("Filename exists").display()
            )?;
            Self::uninstall_dir(&package, &target, env, false)?;
        }

        Ok(())
    }
}

impl Uninstall {
    fn uninstall_dir<S, O, E>(
        source: S,
        target: &Path,
        env: &mut Env<O, E>,
        delete_if_empty: bool,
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
                    let mut target = target.to_path_buf();
                    target.push(source.file_name().expect("Filename exists"));

                    if target.exists() {
                        if source.is_dir() && target.is_dir() {
                            Self::uninstall_dir(&source, &target, env, true)?;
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

        if delete_if_empty && target.is_dir()
            && fs::read_dir(target)
                .with_context(|| format!("Failed to read target {}", target.display()))?
                .next()
                .is_none()
        {
            fs::remove_dir(target)
                .with_context(|| format!("Failed to remove {}", target.display()))?;
            writeln!(env.stdout, "{} removed", target.display())?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::cli::Install;
    use crate::commands::tests::{Tree, create_dirs, create_file};
    use crate::domain::{Source, Target};
    use insta::assert_snapshot;

    fn install(srcdir: &Path, targetdir: &Path, path: &str) {
        let package = path.split('/').next().unwrap();
        let _pkgfile = create_file(srcdir, path, "file content").unwrap();

        let source = Source::from(srcdir);
        let target = Target::from(targetdir);

        Install {
            source: Some(source),
            target: Some(target),
            packages: vec![package.into()],
        }
        .execute(&mut Env::empty())
        .unwrap();
    }

    #[test]
    fn test_uninstall_deletes_symlink() {
        let root = create_dirs();
        install(&root.source, &root.target, "package/package.conf");

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut env = Env::empty();
        Uninstall {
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
    fn test_uninstall_deletes_nested_symlink_and_empty_directory() {
        let root = create_dirs();
        install(&root.source, &root.target, "package/nested/package.conf");

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut env = Env::empty();
        Uninstall {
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
    fn test_uninstall_deletes_nested_symlink_but_not_non_empty_directory() {
        let root = create_dirs();
        install(&root.source, &root.target, "package1/nested/package1.conf");
        install(&root.source, &root.target, "package2/nested/package2.conf");

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut env = Env::empty();
        Uninstall {
            source: Some(source),
            target: Some(target),
            packages: vec!["package1".into()],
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
    fn test_uninstall_keeps_non_symlink() {
        let root = create_dirs();
        create_file(&root.source, "package/package.conf", "file content").unwrap();
        create_file(&root.target, "package.conf", "existing content").unwrap();

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut env = Env::empty();
        Uninstall {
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
