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
                match command
                    .current_dir(package)
                    .arg(&env.home)
                    .envs(env.hooks_exec_env(config))
                    .status()
                {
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
                match command
                    .current_dir(package)
                    .arg(&env.home)
                    .envs(env.hooks_exec_env(config))
                    .status()
                {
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
                } else if let Ok(symlink) = fs.read_link(&target)
                    && symlink == source
                {
                    // nothing
                } else {
                    eprintln!("{} already exists", target.display());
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
    use crate::{config, env};
    use insta::assert_snapshot;
    use std::fs;
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn test_install_creates_symlink() {
        let root = create_dirs();

        create_file(&root.source, "package/package.conf", "package.conf content").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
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
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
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
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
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
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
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
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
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
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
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
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    #[cfg(feature = "i_trust_the_code")]
    fn test_executes_pre_install_hook() {
        let root = create_dirs();
        let path = create_file(
            &root.source,
            "package/strow.d/pre-install",
            "#!/usr/bin/env bash\nenv | grep STROW > env",
        )
        .unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target)
            .add_cli_env("cli_var", "cli_val")
            .add_cli_env("arch", "arch")
            .add_cli_env("desktop_env", "desktop_env")
            .add_cli_env("platform", "platform")
            .add_cli_env("distro", "distro")
            .add_cli_env("hostname", "hostname")
            .add_cli_env("target", "target")
            .add_cli_env("home", "home")
            .build();

        Install {
            packages: vec!["package".into()],
        }
        .execute(
            &mut env,
            &config::ConfigBuilder::default()
                .with_env(config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
                .build(),
        )
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    #[cfg(feature = "i_trust_the_code")]
    fn test_executes_pre_install_hook_and_skips_if_fails() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/package.conf",
            "package.conf contents",
        )
        .unwrap();
        let path = create_file(
            &root.source,
            "package/strow.d/pre-install",
            "#!/usr/bin/env bash\nexit 1",
        )
        .unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();

        Install {
            packages: vec!["package".into()],
        }
        .execute(
            &mut env,
            &config::ConfigBuilder::default()
                .with_env(config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
                .build(),
        )
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    #[cfg(feature = "i_trust_the_code")]
    fn test_executes_post_install_hook() {
        let root = create_dirs();
        let path = create_file(
            &root.source,
            "package/strow.d/post-install",
            "#!/usr/bin/env bash\nenv | grep STROW > env",
        )
        .unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target)
            .add_cli_env("cli_var", "cli_val")
            .add_cli_env("arch", "arch")
            .add_cli_env("desktop_env", "desktop_env")
            .add_cli_env("platform", "platform")
            .add_cli_env("distro", "distro")
            .add_cli_env("hostname", "hostname")
            .add_cli_env("target", "target")
            .add_cli_env("home", "home")
            .build();

        Install {
            packages: vec!["package".into()],
        }
        .execute(
            &mut env,
            &config::ConfigBuilder::default()
                .with_env(config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
                .build(),
        )
        .unwrap();

        assert_result!(root.root, fs);
    }
}
