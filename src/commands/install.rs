use crate::Env;
use crate::cli::Install;
use crate::domain::{ResolveDir, resolve_packages};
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
        let source = self.source.as_ref().resolve_dir(env)?;
        let target = self.target.as_ref().resolve_dir(env)?;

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
    use crate::commands::tests::{Tree, create_dirs, create_file};
    use crate::domain::{Source, Target};
    use insta::assert_snapshot;

    #[test]
    fn test_install_creates_symlinks() {
        let root = create_dirs();

        create_file(&root.source, "package/package.conf", "package.conf content").unwrap();

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut Env::empty())
        .unwrap();

        assert_snapshot!(Tree::new(root.root.path()).walk(&root.target));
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

        assert_snapshot!(Tree::new(root.root.path()).walk(&root.target));

        let stdout = env.stdout_as_str();
        let expected = format!(
            "{} already exists\n",
            root.target.join("package.conf").display()
        );
        assert!(
            stdout.contains(&expected),
            "Expected:{expected}\nIn:\n{stdout}"
        );
    }

    #[test]
    fn test_install_create_nested_dirs() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/nested/package.conf",
            "package.conf contents",
        )
        .unwrap();

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut Env::empty())
        .unwrap();

        assert_snapshot!(Tree::new(root.root.path()).walk(&root.target));
    }

    #[test]
    fn test_install_create_symlinks_in_existing_nested_dirs() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/nested/package.conf",
            "package.conf contents",
        )
        .unwrap();

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut Env::empty())
        .unwrap();

        assert_snapshot!(Tree::new(root.root.path()).walk(&root.target));
    }

    #[test]
    fn test_install_reports_existing_symlinks() {
        let root = create_dirs();
        let pkgfile = create_file(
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

        let targetfile = root.target.join("package.conf");

        assert_snapshot!(Tree::new(root.root.path()).walk(&root.target));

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
