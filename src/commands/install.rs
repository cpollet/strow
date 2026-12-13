use crate::Env;
use crate::cli::Install;
use crate::commands::Command;
use crate::config::Config;
use crate::domain::resolve_packages;
use crate::filesystem::Filesystem;
use anyhow::Context;
use std::path::Path;

impl Command for Install {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        for package in resolve_packages(&self.packages, &env.strow_home, env, config)? {
            println!(
                "Installing {}...",
                package.file_name().expect("Filename exists").display()
            );
            Self::install_dir(&package, &env.home, env.fs)?;
        }

        Ok(())
    }
}

impl Install {
    fn install_dir(source: &Path, target: &Path, fs: &mut dyn Filesystem) -> anyhow::Result<()> {
        for entry in fs
            .read_dir(source)
            .with_context(|| format!("Failed to read source {}", source.display()))?
        {
            let source = entry.path();
            let mut target = target.to_path_buf();
            target.push(source.file_name().expect("Filename exists"));

            if fs.exists(&target) {
                if fs.is_dir(source) && fs.is_dir(&target) {
                    return Self::install_dir(source, &target, fs);
                }

                if let Ok(symlink) = fs.read_link(&target)
                    && symlink == source
                {
                    // nothing
                } else {
                    eprintln!("{} already exists", target.display());
                }
            } else {
                if fs.is_dir(source) {
                    fs.create_dir(&target)
                        .context(format!("Failed to create {}", source.display()))?;
                    return Self::install_dir(source, &target, fs);
                }

                fs.create_symlink(source, &target).context(format!(
                    "Failed to create symlink {} -> {}",
                    target.display(),
                    source.display()
                ))?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::{Tree, assert_result, create_dirs, create_file};
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use insta::assert_snapshot;

    #[test]
    fn test_install_creates_symlink() {
        let root = create_dirs();

        create_file(&root.source, "package/package.conf", "package.conf content").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = Env::new_static_paths(&mut fs, root.source.clone(), root.target.clone());
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = Env::new_static_paths(&mut fs, root.source.clone(), root.target.clone());
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = Env::new_static_paths(&mut fs, root.source.clone(), root.target.clone());
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = Env::new_static_paths(&mut fs, root.source.clone(), root.target.clone());
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = Env::new_static_paths(&mut fs, root.source.clone(), root.target.clone());
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = Env::new_static_paths(&mut fs, root.source.clone(), root.target.clone());
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let mut env = Env::new_static_paths(&mut fs, root.source.clone(), root.target.clone());
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
    }
}
