use crate::Env;
use crate::cli::Uninstall;
use crate::commands::Command;
use crate::config::Config;
use crate::domain::{ResolveDir, resolve_packages};
use anyhow::Context;
use std::path::{Path, PathBuf};

impl Command for Uninstall {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        let source = self.source.as_ref().resolve_dir(env)?;
        let target = self.target.as_ref().resolve_dir(env)?;

        let packages = resolve_packages(&self.packages, &source, env, config)?;
        for package in &packages {
            println!(
                "Uninstalling {}...",
                package.file_name().expect("Filename exists").display()
            );
            Self::uninstall_dir(package, &target, env, false)?;
        }

        if self.full {
            return Self::uninstall_full(&source, &target, &packages, env);
        }

        Ok(())
    }
}

impl Uninstall {
    fn uninstall_dir(
        source: &Path,
        target: &Path,
        env: &mut Env,
        delete_if_empty: bool,
    ) -> anyhow::Result<()> {
        for entry in env
            .fs
            .read_dir(source)
            .with_context(|| format!("Failed to read source {}", source.display()))?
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

    fn uninstall_full(
        source: &Path,
        target: &Path,
        packages: &[PathBuf],
        env: &mut Env,
    ) -> anyhow::Result<()> {
        let invalid_symlinks = Self::collect_invalid_symlinks(source, target, env)?;

        for (from, to) in &invalid_symlinks {
            for package in packages {
                if !to.starts_with(package) {
                    continue;
                }

                env.fs
                    .remove_file(from)
                    .context(format!("Could not remove symlink {}", to.display()))?;

                if let Some(parent) = from.parent()
                    && parent != target
                    && env
                        .fs
                        .read_dir(parent)
                        .context(format!("Could not read {}", to.display()))?
                        .is_empty()
                {
                    env.fs
                        .remove_dir(parent)
                        .context(format!("Could not remove {}", to.display()))?;
                }
            }
        }

        Ok(())
    }

    fn collect_invalid_symlinks(
        source: &Path,
        target: &Path,
        env: &Env,
    ) -> anyhow::Result<Vec<(PathBuf, PathBuf)>> {
        let mut paths = Vec::new();
        for entry in env
            .fs
            .read_dir(target)
            .with_context(|| format!("Failed to read target {}", target.display()))?
        {
            let target = entry.path();

            if env.fs.is_dir(target) {
                paths.append(&mut Self::collect_invalid_symlinks(source, target, env)?);
            } else if env.fs.is_symlink(target) {
                match env.fs.read_link(target) {
                    Ok(link) => {
                        if link.starts_with(source) && !env.fs.exists(&link) {
                            paths.push((target.to_path_buf(), link));
                        }
                    }
                    Err(err) => {
                        eprintln!("Could not read link for {}: {}", target.display(), err);
                    }
                }
            }
        }
        Ok(paths)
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
    use std::fs;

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
            full: false,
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
            full: false,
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
            full: false,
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
            full: false,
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
    fn test_uninstall_does_not_remove_symlink_to_missing_source_files() {
        let root = create_dirs();

        create_file(&root.source, "package/package.conf", "file content").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Install {
            source: Some(Source::from(&root.source)),
            target: Some(Target::from(&root.target)),
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        fs::remove_file(root.source.as_path().join("package/package.conf")).unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Uninstall {
            source: Some(Source::from(&root.source)),
            target: Some(Target::from(&root.target)),
            packages: vec!["package".into()],
            full: false,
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
    fn test_uninstall_removes_symlink_to_missing_source_files() {
        let root = create_dirs();

        create_file(&root.source, "package/.config/package.conf", "file content").unwrap();
        create_file(&root.source, "other/.config/other.conf", "file content").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Install {
            source: Some(Source::from(&root.source)),
            target: Some(Target::from(&root.target)),
            packages: vec!["package".into(), "other".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        fs::remove_file(root.source.as_path().join("package/.config/package.conf")).unwrap();
        fs::remove_file(root.source.as_path().join("other/.config/other.conf")).unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Uninstall {
            source: Some(Source::from(&root.source)),
            target: Some(Target::from(&root.target)),
            packages: vec!["package".into()],
            full: true,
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
    fn test_uninstall_removes_symlink_to_missing_source_files_and_empty_directories() {
        let root = create_dirs();

        create_file(&root.source, "package/.config/package.conf", "file content").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Install {
            source: Some(Source::from(&root.source)),
            target: Some(Target::from(&root.target)),
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        fs::remove_file(root.source.as_path().join("package/.config/package.conf")).unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Uninstall {
            source: Some(Source::from(&root.source)),
            target: Some(Target::from(&root.target)),
            packages: vec!["package".into()],
            full: true,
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
