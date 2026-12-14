use crate::Env;
use crate::cli::Install;
use crate::commands::Command;
use crate::config::Config;
use crate::domain::resolve_packages;
use crate::filesystem::Filesystem;
use anyhow::Context;
use std::path::Path;
use std::process;

impl Command for Install {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        for package in &resolve_packages(&self.packages, &env.strow_home, env, config)? {
            println!(
                "Installing {}...",
                package.file_name().expect("has a name").display()
            );

            let script = package.as_path().join("strow.d").join("pre-install");
            if env.fs.is_file(&script) {
                println!("execute {}", script.display());
                let mut command = process::Command::new(&script);
                match command.current_dir(package).arg(&env.home).status() {
                    Ok(status) => {
                        if !status.success() {
                            println!(
                                "{} returned non-zero status code, skipping package",
                                script.display()
                            );
                            continue;
                        }
                    }
                    Err(e) => {
                        eprintln!(
                            "Could not execute {}, skipping package: {}",
                            script.display(),
                            e
                        );
                        continue;
                    }
                }
            }

            Self::install_dir(package, &env.home, 0, env.fs)?;

            let script = package.as_path().join("strow.d").join("post-install");
            if env.fs.is_file(&script) {
                println!("execute {}", script.display());
                let mut command = process::Command::new(&script);
                match command.current_dir(package).arg(&env.home).status() {
                    Ok(status) => {
                        if !status.success() {
                            eprintln!("{} returned non-zero status code", script.display());
                        }
                    }
                    Err(e) => {
                        eprintln!("Could not execute {}: {}", script.display(), e);
                    }
                }
            }
        }

        Ok(())
    }
}

impl Install {
    fn install_dir(
        source: &Path,
        target: &Path,
        depth: usize,
        fs: &mut dyn Filesystem,
    ) -> anyhow::Result<()> {
        let entries = fs
            .read_dir(source)
            .with_context(|| format!("Failed to read source {}", source.display()))?;

        for entry in &entries {
            let source = entry.path();
            let mut target = target.to_path_buf();
            target.push(source.file_name().expect("Filename exists"));

            if fs.exists(&target) {
                if fs.is_dir(source) && fs.is_dir(&target) {
                    Self::install_dir(source, &target, depth + 1, fs)?;
                } else {
                    if let Ok(symlink) = fs.read_link(&target)
                        && symlink == source
                    {
                        // nothing
                    } else {
                        eprintln!("{} already exists", target.display());
                    }
                }
            } else if fs.is_dir(source) {
                if depth > 0
                    || source
                        .file_name()
                        .is_some_and(|filename| filename != "strow.d")
                {
                    fs.create_dir(&target)
                        .context(format!("Failed to create {}", source.display()))?;

                    Self::install_dir(source, &target, depth + 1, fs)?;
                }
            } else {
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

    #[test]
    fn test_install_reports_skips_strow_d_directory_in_package_root() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/package.conf",
            "package.conf contents",
        )
        .unwrap();
        create_file(&root.source, "package/strow.d/ignored", "ignored contents").unwrap();
        create_file(
            &root.source,
            "package/nested/strow.d/package.conf",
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
}
