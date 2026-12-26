use crate::Env;
use crate::cli::Uninstall;
use crate::commands::Command;
use crate::config::Config;
use crate::domain::resolve_packages;
use crate::filesystem::Filesystem;
use anyhow::Context;
use std::path::{Path, PathBuf};
use std::process;

impl Command for Uninstall {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        let packages = resolve_packages(&self.packages, &env.strow_home, env)?;
        for package in &packages {
            println!(
                "Uninstalling {}...",
                package.file_name().expect("has a name").display()
            );

            let script = package.as_path().join("strow.d").join("pre_uninstall");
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

            Self::uninstall_dir(package, &env.home, env.fs, false)?;

            let script = package.as_path().join("strow.d").join("post_uninstall");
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

        if self.full {
            return Self::uninstall_full(&env.strow_home, &env.home, &packages, env.fs);
        }

        Ok(())
    }
}

impl Uninstall {
    /// Removes files from `target` that are present in `source`.
    fn uninstall_dir(
        source: &Path,
        target: &Path,
        fs: &mut dyn Filesystem,
        delete_if_empty: bool,
    ) -> anyhow::Result<()> {
        for entry in fs
            .read_dir(source)
            .with_context(|| format!("Failed to read source {}", source.display()))?
        {
            let source = entry.path();
            let mut target = target.to_path_buf();
            target.push(source.file_name().expect("Filename exists"));

            if fs.exists(&target) {
                if fs.is_dir(source) && fs.is_dir(&target) {
                    if let Err(e) = Self::uninstall_dir(source, &target, fs, true) {
                        eprintln!("Could not uninstall {}: {}", target.display(), e);
                    }
                } else if fs.are_same(&target, source) {
                    if let Err(e) = fs.remove_file(target.as_ref()) {
                        eprintln!("Could not remove {}: {}", target.display(), e);
                    }
                } else {
                    eprintln!(
                        "{} is not identical to {}; skipping",
                        target.display(),
                        source.display()
                    );
                }
            }
        }

        if delete_if_empty
            && fs.is_dir(target)
            && fs
                .read_dir(target)
                .with_context(|| format!("Failed to read target {}", target.display()))?
                .is_empty()
        {
            fs.remove_dir(target)
                .with_context(|| format!("Failed to remove {}", target.display()))?;
        }

        Ok(())
    }

    /// Deletes symlinks from `target` that point to an inexistent file in `source`.
    fn uninstall_full(
        source: &Path,
        target: &Path,
        packages: &[PathBuf],
        fs: &mut dyn Filesystem,
    ) -> anyhow::Result<()> {
        let invalid_symlinks = Self::collect_invalid_symlinks(source, target, fs)?;

        for (from, to) in &invalid_symlinks {
            for package in packages {
                if !to.starts_with(package) {
                    continue;
                }

                // todo fix error reporting
                fs.remove_file(from)
                    .context(format!("Could not remove symlink {}", to.display()))?;

                if let Some(parent) = from.parent()
                    && parent != target
                    && fs
                        .read_dir(parent)
                        // todo fix error reporting
                        .context(format!("Could not read {}", to.display()))?
                        .is_empty()
                {
                    fs.remove_dir(parent)
                        // todo fix error reporting
                        .context(format!("Could not remove {}", to.display()))?;
                }
            }
        }

        Ok(())
    }

    fn collect_invalid_symlinks(
        source: &Path,
        target: &Path,
        fs: &mut dyn Filesystem,
    ) -> anyhow::Result<Vec<(PathBuf, PathBuf)>> {
        let mut paths = Vec::new();
        for entry in fs
            .read_dir(target)
            // todo fix error reporting
            .with_context(|| format!("Failed to read target {}", target.display()))?
        {
            let target = entry.path();

            if fs.is_dir(target) {
                // todo fix error reporting
                paths.append(&mut Self::collect_invalid_symlinks(source, target, fs)?);
            } else if fs.is_symlink(target) {
                match fs.read_link(target) {
                    Ok(link) => {
                        if link.starts_with(source) && !fs.exists(&link) {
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
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use crate::{config, env};
    use insta::assert_snapshot;
    use std::fs;
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    fn install(srcdir: &Path, targetdir: &Path, path: &str) {
        let _pkgfile = create_file(srcdir, path, "file content").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, srcdir, targetdir).build();
        Install {
            dotfiles: false,
            packages: vec![path.split('/').next().unwrap().into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();
    }

    #[test]
    fn test_uninstall_deletes_symlink() {
        let root = create_dirs();

        install(&root.source, &root.target, "package/package.conf");
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Uninstall {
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Uninstall {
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Uninstall {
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

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Uninstall {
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
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            dotfiles: false,
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        fs::remove_file(root.source.as_path().join("package/package.conf")).unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Uninstall {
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

        create_file(&root.source, "package/config/package.conf", "file content").unwrap();
        create_file(&root.source, "other/config/other.conf", "file content").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            dotfiles: false,
            packages: vec!["package".into(), "other".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        fs::remove_file(root.source.as_path().join("package/config/package.conf")).unwrap();
        fs::remove_file(root.source.as_path().join("other/config/other.conf")).unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Uninstall {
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

        create_file(&root.source, "package/config/package.conf", "file content").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            dotfiles: false,
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        fs::remove_file(root.source.as_path().join("package/config/package.conf")).unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Uninstall {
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
    #[cfg(feature = "i_trust_the_code")]
    fn test_executes_pre_uninstall_hook() {
        let root = create_dirs();
        install(&root.source, &root.target, "package/package.conf");

        let path = create_file(
            &root.source,
            "package/strow.d/pre_uninstall",
            "#!/usr/bin/env bash\nenv | grep STROW | sort > env",
        )
        .unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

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

        Uninstall {
            packages: vec!["package".into()],
            full: false,
        }
        .execute(
            &mut env,
            &config::ConfigBuilder::default()
                .with_env(config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
                .build(),
        )
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }

    #[test]
    #[cfg(feature = "i_trust_the_code")]
    fn test_executes_pre_uninstall_hook_and_skips_if_fails() {
        let root = create_dirs();
        install(&root.source, &root.target, "package/package.conf");

        let path = create_file(
            &root.source,
            "package/strow.d/pre_uninstall",
            "#!/usr/bin/env bash\nexit 1",
        )
        .unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();

        Uninstall {
            packages: vec!["package".into()],
            full: false,
        }
        .execute(
            &mut env,
            &config::ConfigBuilder::default()
                .with_env(config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
                .build(),
        )
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }

    #[test]
    #[cfg(feature = "i_trust_the_code")]
    fn test_executes_post_uninstall_hook() {
        let root = create_dirs();
        install(&root.source, &root.target, "package/package.conf");

        let path = create_file(
            &root.source,
            "package/strow.d/post_uninstall",
            "#!/usr/bin/env bash\nenv | grep STROW | sort > env",
        )
        .unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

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

        Uninstall {
            packages: vec!["package".into()],
            full: false,
        }
        .execute(
            &mut env,
            &config::ConfigBuilder::default()
                .with_env(config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
                .build(),
        )
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }
}
