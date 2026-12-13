use crate::Env;
use crate::cli::Uninstall;
use crate::commands::Command;
use crate::config::Config;
use crate::domain::{ResolveDir, resolve_packages};
use anyhow::Context;
use std::fmt::Debug;
use std::path::Path;

impl Command for Uninstall {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        let source = self.source.as_ref().resolve_dir(env)?;
        let target = self.target.as_ref().resolve_dir(env)?;

        for package in resolve_packages(&self.packages, &source, env, config)? {
            println!(
                "Uninstalling {}...",
                package.file_name().expect("Filename exists").display()
            );
            Self::uninstall_dir(&package, &target, env, false)?;
        }

        Ok(())
    }
}

impl Uninstall {
    fn uninstall_dir<S>(
        source: S,
        target: &Path,
        env: &mut Env,
        delete_if_empty: bool,
    ) -> anyhow::Result<()>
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
                    Self::uninstall_dir(source, &target, env, true)?;
                } else if let Ok(symlink) = env.fs.read_link(&target)
                    && symlink == source
                {
                    env.fs
                        .remove_file(target.as_ref())
                        .with_context(|| format!("Failed to remove {}", target.display()))?;
                } else {
                    eprintln!(
                        "{} is not a symlink to {}",
                        target.display(),
                        source.display()
                    );
                }
            }
        }

        if delete_if_empty
            && env.fs.is_dir(target)
            && env
                .fs
                .read_dir(target)
                .with_context(|| format!("Failed to read target {}", target.display()))?
                .is_empty()
        {
            env.fs
                .remove_dir(target)
                .with_context(|| format!("Failed to remove {}", target.display()))?;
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
    use crate::env::EnvBuilder;
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use insta::assert_snapshot;

    fn install(srcdir: &Path, targetdir: &Path, path: &str) {
        let _pkgfile = create_file(srcdir, path, "file content").unwrap();

        let source = Source::from(srcdir);
        let target = Target::from(targetdir);

        Install {
            source: Some(source),
            target: Some(target),
            packages: vec![path.split('/').next().unwrap().into()],
        }
        .execute(
            &mut EnvBuilder::new(&mut PhysicalFilesystem).build(),
            &Config::default(),
        )
        .unwrap();
    }

    #[test]
    fn test_uninstall_deletes_symlink() {
        let root = create_dirs();

        install(&root.source, &root.target, "package/package.conf");
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Uninstall {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }

    #[test]
    fn test_uninstall_deletes_nested_symlink_and_empty_directory() {
        let root = create_dirs();

        install(&root.source, &root.target, "package/nested/package.conf");
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Uninstall {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }

    #[test]
    fn test_uninstall_deletes_nested_symlink_but_not_non_empty_directory() {
        let root = create_dirs();

        install(&root.source, &root.target, "package1/nested/package1.conf");
        install(&root.source, &root.target, "package2/nested/package2.conf");
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Uninstall {
            source: Some(source),
            target: Some(target),
            packages: vec!["package1".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }

    #[test]
    fn test_uninstall_keeps_non_symlink() {
        let root = create_dirs();

        create_file(&root.source, "package/package.conf", "file content").unwrap();
        create_file(&root.target, "package.conf", "existing content").unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Uninstall {
            source: Some(source),
            target: Some(target),
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }
}
