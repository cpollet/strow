use crate::Env;
use crate::cli::Check;
use crate::commands::Command;
use crate::config::Config;
use crate::filesystem::Filesystem;
use anyhow::Context;
use std::path::Path;

impl Command for Check {
    fn execute(self, env: &mut Env, _config: &Config) -> anyhow::Result<()> {
        self.check_dir(&env.strow_home, &env.home, env.fs)
    }
}

impl Check {
    fn check_dir(
        &self,
        source: &Path,
        target: &Path,
        fs: &mut dyn Filesystem,
    ) -> anyhow::Result<()> {
        for entry in fs
            .read_dir(target)
            .with_context(|| format!("Failed to read target {}", target.display()))?
        {
            let target = entry.path();

            if fs.is_dir(target) {
                if let Err(e) = self.check_dir(source, target, fs) {
                    eprintln!("Could not check directory {}: {}", target.display(), e);
                }
            } else if fs.is_symlink(target) {
                match fs.read_link(target) {
                    Ok(link) => {
                        if link.starts_with(source) && !fs.exists(&link) {
                            println!("{} -> {} is invalid", target.display(), link.display());

                            if self.clean
                                && let Err(e) = fs.remove_file(target)
                            {
                                eprintln!("Failed to remove {}: {}", target.display(), e);
                            }
                        }
                    }
                    Err(err) => {
                        eprintln!("Could not read link for {}: {}", target.display(), err);
                    }
                }
            }
            // todo we may try to find the file in all packages
            //  else if fs.is_file(target) {
            //  }

            if self.clean && fs.is_dir(target) {
                let is_empty = match fs.read_dir(target) {
                    Ok(content) => content.is_empty(),
                    Err(err) => {
                        eprintln!("Could not read {}: {}", target.display(), err);
                        false
                    }
                };

                if is_empty && let Err(e) = fs.remove_dir(target) {
                    eprintln!("Failed to remove {}: {e}", target.display());
                }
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
    use crate::env;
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            dotfiles: false,
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        root
    }

    #[test]
    fn test_check_dir_does_not_remove_valid_symlinks() {
        let root = setup();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Check { clean: true }
            .execute(&mut env, &Config::default())
            .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    fn test_check_dir_keeps_invalid_managed_symlinks() {
        let root = setup();

        fs::remove_file(root.source.as_path().join("package/.config/package.conf")).unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Check { clean: false }
            .execute(&mut env, &Config::default())
            .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    fn test_check_dir_removes_invalid_managed_symlinks() {
        let root = setup();

        fs::remove_file(root.source.as_path().join("package/.config/package.conf")).unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Check { clean: true }
            .execute(&mut env, &Config::default())
            .unwrap();

        assert_result!(root.root, fs);
    }
}
