use crate::Env;
use crate::cli::Uninstall;
use crate::commands::Command;
use crate::config::Config;
use crate::domain::{ResolvedPackage, resolve_packages};
use crate::filesystem::Filesystem;
use anyhow::Context;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};

impl Command for Uninstall {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        let resolved_packages = resolve_packages(&self.packages, &env.source, env.fs)?;
        for package in &resolved_packages {
            println!(
                "Uninstalling {package_name}...",
                package_name = package.name()
            );

            let config = match package.local_config(env.fs, config) {
                Ok(config) => config,
                Err(e) => {
                    match e.source() {
                        Some(s) => {
                            eprintln!(
                                "Skipping {package_name}: {e}; {s}",
                                package_name = package.name(),
                            );
                        }
                        None => {
                            eprintln!(
                                "Skipping {package_name}: {e}",
                                package_name = package.name()
                            );
                        }
                    }
                    continue;
                }
            };

            if let Some(mut command) = package.pre_uninstall(env, &config) {
                println!("execute {command}");
                match command.status() {
                    Ok(status) => {
                        if !status.success() {
                            println!(
                                "{command} returned non-zero status code, skipping {package_name}",
                                package_name = package.name()
                            );
                            continue;
                        }
                    }
                    Err(e) => {
                        eprintln!(
                            "Could not execute {command}, skipping {package_name}: {e}",
                            package_name = package.name()
                        );
                        continue;
                    }
                }
            }

            let fileset = package.collect_files(env, &config)?;
            let mut directories = HashSet::with_capacity(fileset.len());
            for file in fileset.iter() {
                if env.fs.exists(&file.target) {
                    if !env.fs.are_same(&file.target, &file.source) {
                        // todo implement `fix` command to see the diff and chose which one to keep
                        // todo add `force` option to delete even if files dont match
                        eprintln!(
                            "{} source and target files are different; skipping",
                            file.target.display()
                        );
                        continue;
                    }

                    if let Err(e) = env.fs.remove_file(&file.target) {
                        eprintln!(
                            "Failed to uninstall {} -> {}: {e}",
                            file.target.display(),
                            file.source.display()
                        );
                    }
                }

                if let Some(parent) = file.target.parent() {
                    directories.insert(parent);
                }
            }

            let more_directories = if self.full {
                Self::uninstall_full(&env.source, &env.target, &resolved_packages, env.fs)
                    .inspect_err(|e| {
                        eprintln!("Could not fully uninstall: {e}");
                    })
                    .ok()
                    .unwrap_or_default()
            } else {
                Vec::default()
            };

            directories.extend(more_directories.iter().filter_map(|f| f.parent()));

            Self::cleanup_empty_dirs(VecDeque::from_iter(directories), &env.target, env.fs);

            if let Some(mut command) = package.post_uninstall(env, &config) {
                println!("execute {command}");
                match command.status() {
                    Ok(status) => {
                        if !status.success() {
                            eprintln!("{command} returned non-zero status code");
                        }
                    }
                    Err(e) => {
                        eprintln!("Could not execute {command}: {e}");
                    }
                }
            }
        }

        Ok(())
    }
}

impl Uninstall {
    /// Deletes symlinks from `target` that point to an inexistent file in `source`. Returns the
    /// deleted files paths
    fn uninstall_full(
        source: &Path,
        target: &Path,
        packages: &[ResolvedPackage],
        fs: &mut dyn Filesystem,
    ) -> anyhow::Result<Vec<PathBuf>> {
        let mut symlinks = Vec::new();

        for (from, to) in Self::collect_invalid_symlinks(source, target, fs)? {
            for package in packages {
                if to.starts_with(&package.path) {
                    if let Err(e) = fs.remove_file(&from) {
                        eprintln!("Could not remove symlink {}: {}", to.display(), e);
                    } else {
                        symlinks.push(from);
                    }

                    // A file cannot be in more than 1 package. After we found one, it's safe so
                    // skip all the others
                    break;
                }
            }
        }

        Ok(symlinks)
    }

    fn collect_invalid_symlinks(
        source: &Path,
        target: &Path,
        fs: &mut dyn Filesystem,
    ) -> anyhow::Result<Vec<(PathBuf, PathBuf)>> {
        let mut paths = Vec::new();
        for entry in fs
            .read_dir(target)
            .with_context(|| format!("Could not read directory {}", target.display()))?
        {
            let target = entry.into_path_buf();

            if fs.is_dir(&target) {
                match Self::collect_invalid_symlinks(source, &target, fs) {
                    Ok(mut new_paths) => paths.append(&mut new_paths),
                    Err(e) => {
                        eprintln!("{e}");
                    }
                }
            } else if fs.is_symlink(&target) {
                match fs.read_link(&target) {
                    Ok(link) => {
                        if link.starts_with(source) && !fs.exists(&link) {
                            paths.push((target, link));
                        }
                    }
                    Err(e) => {
                        eprintln!("Could not read link for {}: {}", target.display(), e);
                    }
                }
            }
        }
        Ok(paths)
    }

    fn cleanup_empty_dirs(
        mut directories: VecDeque<&Path>,
        target: &Path,
        fs: &mut dyn Filesystem,
    ) {
        while let Some(dir) = directories.pop_front() {
            if dir != target && fs.is_empty(dir) {
                if let Err(e) = fs.remove_dir(dir) {
                    eprintln!("Could not delete {dir}: {e}", dir = dir.display());
                } else if let Some(parent) = dir.parent() {
                    directories.push_back(parent);
                }
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::cli::Install;
    use crate::env;
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use insta::assert_snapshot;
    use std::fs;

    use crate::tests_helpers::{Dirs, Tree};

    fn install(dirs: &Dirs, path: &str) {
        let _ = dirs.create_source_file(path, "file content").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &dirs.source, &dirs.target).build();
        Install {
            packages: vec![path.split('/').next().unwrap().into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();
    }

    #[test]
    fn test_uninstall_deletes_nested_symlink_and_empty_directories() {
        let root = Dirs::new();

        install(&root, "package/nested1/nested2/package.conf");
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
    fn test_uninstall_deletes_nested_symlink_but_not_non_empty_directories() {
        let root = Dirs::new();

        install(&root, "package1/nested/package1.conf");
        install(&root, "package2/nested/package2.conf");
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
        let root = Dirs::new();

        root.create_source_file("package/package.conf", "file content")
            .unwrap();
        root.create_target_file("package.conf", "existing content")
            .unwrap();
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
        let root = Dirs::new();

        install(&root, "package/package.conf");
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
        let root = Dirs::new();

        install(&root, "package/config/package.conf");
        install(&root, "other/config/other.conf");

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
        let root = Dirs::new();

        install(&root, "package/config/package.conf");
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
    #[cfg(all(feature = "i_trust_the_code", unix))]
    fn test_executes_pre_uninstall_hook() {
        let root = Dirs::new();
        install(&root, "package/package.conf");

        let pre_uninstall = root
            .create_source_file(
                "package/strow.d/pre_uninstall",
                "#!/usr/bin/env bash\nenv | grep STROW | sort > env",
            )
            .unwrap();
        fs::set_permissions(
            &pre_uninstall,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target)
            .add_cli_env("cli_var", "cli_val")
            .add_cli_env("arch", "arch")
            .add_cli_env("desktop_env", "desktop_env")
            .add_cli_env("platform", "platform")
            .add_cli_env("distro", "distro")
            .add_cli_env("hostname", "hostname")
            .add_cli_env("source", "source")
            .add_cli_env("target", "target")
            .add_cli_env("home", "home")
            .build();

        Uninstall {
            packages: vec!["package".into()],
            full: false,
        }
        .execute(
            &mut env,
            &crate::config::ConfigBuilder::default()
                .with_env(crate::config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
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
    #[cfg(all(feature = "i_trust_the_code", unix))]
    fn test_executes_pre_uninstall_hook_and_skips_if_fails() {
        let root = Dirs::new();
        install(&root, "package/package.conf");

        let pre_uninstall = root
            .create_source_file(
                "package/strow.d/pre_uninstall",
                "#!/usr/bin/env bash\nexit 1",
            )
            .unwrap();
        fs::set_permissions(
            &pre_uninstall,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();

        Uninstall {
            packages: vec!["package".into()],
            full: false,
        }
        .execute(
            &mut env,
            &crate::config::ConfigBuilder::default()
                .with_env(crate::config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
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
    #[cfg(all(feature = "i_trust_the_code", unix))]
    fn test_executes_post_uninstall_hook() {
        let root = Dirs::new();
        install(&root, "package/package.conf");

        let post_uninstall = root
            .create_source_file(
                "package/strow.d/post_uninstall",
                "#!/usr/bin/env bash\nenv | grep STROW | sort > env",
            )
            .unwrap();
        fs::set_permissions(
            &post_uninstall,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target)
            .add_cli_env("cli_var", "cli_val")
            .add_cli_env("arch", "arch")
            .add_cli_env("desktop_env", "desktop_env")
            .add_cli_env("platform", "platform")
            .add_cli_env("distro", "distro")
            .add_cli_env("hostname", "hostname")
            .add_cli_env("source", "source")
            .add_cli_env("target", "target")
            .add_cli_env("home", "home")
            .build();

        Uninstall {
            packages: vec!["package".into()],
            full: false,
        }
        .execute(
            &mut env,
            &crate::config::ConfigBuilder::default()
                .with_env(crate::config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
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
