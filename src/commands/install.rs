use crate::Env;
use crate::cli::Install;
use crate::commands::Command;
use crate::config::Config;
use crate::domain::{ResolveDir, resolve_packages};
use anyhow::Context;
use std::fmt::Debug;
use std::path::Path;

impl Command for Install {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        let source = self.source.as_ref().resolve_dir(env)?;
        let target = self.target.as_ref().resolve_dir(env)?;

        for package in resolve_packages(&self.packages, &source, env, config)? {
            println!(
                "Installing {}...",
                package.file_name().expect("Filename exists").display()
            );
            Self::install_dir(&package, &target, env)?;
        }

        Ok(())
    }
}

impl Install {
    fn install_dir<S>(source: S, target: &Path, env: &mut Env) -> anyhow::Result<()>
    where
        S: AsRef<Path> + Debug,
    {
        for entry in env
            .fs
            .read_dir(source.as_ref())
            .with_context(|| format!("Failed to read source {}", source.as_ref().display()))?
        {
            let source = entry.path();
            let mut target = target.to_path_buf();
            target.push(source.file_name().expect("Filename exists"));

            if env.fs.exists(&target) {
                if env.fs.is_dir(source) && env.fs.is_dir(&target) {
                    Self::install_dir(source, &target, env)?;
                } else if let Ok(symlink) = env.fs.read_link(&target)
                    && symlink == source
                {
                    // nothing
                } else {
                    eprintln!("{} already exists", target.display());
                }
            } else {
                if env.fs.is_dir(source) {
                    env.fs
                        .create_dir(&target)
                        .context(format!("Failed to create {}", source.display()))?;
                    Self::install_dir(source, &target, env)?;
                } else {
                    env.fs.create_symlink(source, &target).context(format!(
                        "Failed to create symlink {} -> {}",
                        target.display(),
                        source.display()
                    ))?;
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
    use crate::env::EnvBuilder;
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use insta::assert_snapshot;

    #[test]
    fn test_install_creates_symlink() {
        let root = create_dirs();

        create_file(&root.source, "package/package.conf", "package.conf content").unwrap();

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_snapshot!(format!(
            "{}\n{:#?}",
            Tree::new(root.root.path()).walk(root.root.path()),
            fs.records(root.root.path().canonicalize().unwrap()),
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_snapshot!(format!(
            "{}\n{:#?}",
            Tree::new(root.root.path()).walk(root.root.path()),
            fs.records(root.root.path().canonicalize().unwrap()),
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_snapshot!(format!(
            "{}\n{:#?}",
            Tree::new(root.root.path()).walk(root.root.path()),
            fs.records(root.root.path().canonicalize().unwrap()),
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_snapshot!(format!(
            "{}\n{:#?}",
            Tree::new(root.root.path()).walk(root.root.path()),
            fs.records(root.root.path().canonicalize().unwrap()),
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_snapshot!(format!(
            "{}\n{:#?}",
            Tree::new(root.root.path()).walk(root.root.path()),
            fs.records(root.root.path().canonicalize().unwrap()),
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        Install {
            source: Some(source.clone()),
            target: Some(target.clone()),
            packages: vec!["package".into()],
        }
        .execute(&mut EnvBuilder::new(&mut fs).build(), &Config::default())
        .unwrap();

        let mut env = EnvBuilder::new(&mut fs).build();
        Install {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_snapshot!(format!(
            "{}\n{:#?}",
            Tree::new(root.root.path()).walk(root.root.path()),
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }
}
