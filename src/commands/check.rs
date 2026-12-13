use crate::Env;
use crate::cli::Check;
use crate::commands::Command;
use crate::config::Config;
use crate::domain::ResolveDir;
use anyhow::Context;
use std::path::Path;

impl Command for Check {
    fn execute(self, env: &mut Env, _config: &Config) -> anyhow::Result<()> {
        let source = self.source.as_ref().resolve_dir(env)?;
        let target = self.target.as_ref().resolve_dir(env)?;

        self.check_dir(&source, &target, env)
    }
}

impl Check {
    fn check_dir(&self, source: &Path, target: &Path, env: &mut Env) -> anyhow::Result<()> {
        for entry in env
            .fs
            .read_dir(target)
            .with_context(|| format!("Failed to read target {}", target.display()))?
        {
            let target = entry.path();

            if env.fs.is_dir(target) {
                self.check_dir(source, target, env)?;
            } else if env.fs.is_symlink(target) {
                match env.fs.read_link(target) {
                    Ok(link) => {
                        if link.starts_with(source) && !env.fs.exists(&link) {
                            println!("{} -> {} is invalid", target.display(), link.display());

                            if self.clean {
                                env.fs.remove_file(target).with_context(|| {
                                    format!("Failed to remove {}", target.display())
                                })?;
                            }
                        }
                    }
                    Err(err) => {
                        eprintln!("Could not read link for {}: {}", target.display(), err);
                    }
                }
            }

            if self.clean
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
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Install;
    use crate::commands::tests::{Dirs, Tree, assert_result, create_dirs, create_file};
    use crate::domain::{Source, Target};
    use crate::env::EnvBuilder;
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use insta::assert_snapshot;
    use std::fs;

    fn setup() -> Dirs {
        let root = create_dirs();

        create_file(
            &root.source,
            "package/.config/package.conf",
            "package.conf content",
        )
        .unwrap();

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Install {
            source: Some(source.clone()),
            target: Some(target.clone()),
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        root
    }

    #[test]
    fn test_check_dir_does_not_remove_valid_symlinks() {
        let root = setup();
        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Check {
            source: Some(source),
            target: Some(target),
            clean: true,
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    fn test_check_dir_keeps_invalid_managed_symlinks() {
        let root = setup();
        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        fs::remove_file(root.source.as_path().join("package/.config/package.conf")).unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Check {
            source: Some(source),
            target: Some(target),
            clean: false,
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    fn test_check_dir_removes_invalid_managed_symlinks() {
        let root = setup();
        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        fs::remove_file(root.source.as_path().join("package/.config/package.conf")).unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Check {
            source: Some(source),
            target: Some(target),
            clean: true,
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
    }
}
