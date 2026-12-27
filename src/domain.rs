use crate::config;
use crate::config::{Config, Mode};
use crate::env::Env;
use crate::filesystem::{Filesystem, Object};
use anyhow::{Context, anyhow};
use clap::Parser;
use regex::Regex;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::fmt::{Display, Formatter};
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::{io, process, slice, vec};

#[derive(Debug, Eq, PartialEq)]
pub struct ResolvedPackage<'p> {
    /// The directory where the package directory lies (`STROW_SOURCE`)
    source: &'p Path,
    /// The full path to the package directory (`STROW_SOURCE/package`)
    pub path: PathBuf,
}

impl ResolvedPackage<'_> {
    pub fn name(&self) -> &str {
        self.path
            .file_name()
            .expect("was build from a name")
            .to_str()
            .expect("was build from an UTF-8 string")
    }

    fn d_path(&self) -> PathBuf {
        self.path.join("strow.d")
    }

    pub fn local_config<'c>(
        &self,
        fs: &dyn Filesystem,
        root_config: &'c Config,
    ) -> anyhow::Result<Cow<'c, Config>> {
        let config_path = self.d_path().join("config.yml");

        if fs.is_file(&config_path) {
            config::load_config(config_path)
                .with_context(|| {
                    anyhow!(
                        "Could not load config for package {package_name}",
                        package_name = self.name()
                    )
                })
                .map(|c| Cow::Owned(c.merge_into(root_config)))
        } else {
            Ok(Cow::Borrowed(root_config))
        }
    }

    fn command(&self, path: PathBuf, env: &Env, config: &Config) -> Option<Command> {
        if env.fs.is_file(&path) {
            let mut command = process::Command::new(&path);
            command
                .current_dir(&self.path)
                .arg(&env.target)
                .envs(env.hooks_exec_env(config));
            Some(Command { command, path })
        } else {
            None
        }
    }

    pub fn pre_install(&self, env: &Env, config: &Config) -> Option<Command> {
        self.command(self.d_path().join("pre_install"), env, config)
    }

    pub fn post_install(&self, env: &Env, config: &Config) -> Option<Command> {
        self.command(self.d_path().join("post_install"), env, config)
    }

    pub fn pre_uninstall(&self, env: &Env, config: &Config) -> Option<Command> {
        self.command(self.d_path().join("pre_uninstall"), env, config)
    }

    pub fn post_uninstall(&self, env: &Env, config: &Config) -> Option<Command> {
        self.command(self.d_path().join("post_uninstall"), env, config)
    }

    pub fn collect_files(&self, env: &Env, config: &Config) -> anyhow::Result<FileSet> {
        // todo: merge ignores and overrides?
        let ignores = self.build_ignore_list(self.source, config);
        let overrides = self.build_overrides(self.source, config);
        let mode = config.mode.unwrap_or_default();

        let mut dirs = VecDeque::new();
        dirs.push_front(Cow::Borrowed(&self.path));

        let mut files = Vec::new();

        while let Some(dir) = dirs.pop_front() {
            let entries = env
                .fs
                .read_dir(&dir)
                .with_context(|| format!("Failed to read {}", dir.display()))?;

            for entry in entries
                .into_iter()
                .filter(|entry| !entry.matches_any(&ignores))
            {
                match entry {
                    Object::Directory(dir) => dirs.push_front(Cow::Owned(dir)),
                    Object::File(file) | Object::Symlink(file) => {
                        if let Ok(relative_path) = file.strip_prefix(&self.path) {
                            let mode = match overrides
                                .iter()
                                .find(|(_mode, regex)| regex.is_match(&file.display().to_string()))
                            {
                                Some((mode, ..)) => *mode,
                                None => mode,
                            };

                            let file = File {
                                target: env.target.join(relative_path),
                                source: file,
                                mode,
                            };

                            let file = if config.dotfiles.unwrap_or_default() {
                                file.replace_dot_prefix(&env.target)
                            } else {
                                file
                            };

                            files.push(file);
                        }
                    }
                }
            }
        }

        Ok(FileSet(files))
    }

    fn build_ignore_list(&self, strow_source: &Path, config: &Config) -> Vec<Regex> {
        config
            .ignores
            .iter()
            .map(String::as_str)
            .chain(
                include_str!("strowignore.txt")
                    .split('\n')
                    .map(str::trim)
                    .filter(|s| !s.is_empty()),
            )
            .map(|line| {
                match line
                    .strip_prefix(|c| c == '^' || c == '/')
                    .map_or((line, false), |line| (line, true))
                {
                    (line, true) => format!(
                        "^{}/{}/{}",
                        regex::escape(strow_source.display().to_string().as_str()),
                        regex::escape(self.name()),
                        line
                    ),
                    (line, false) => format!(
                        "^{}/{}/(.*/)*{}",
                        regex::escape(strow_source.display().to_string().as_str()),
                        regex::escape(self.name()),
                        line
                    ),
                }
            })
            .filter_map(|pattern| {
                Regex::new(&pattern)
                    .inspect_err(|e| eprintln!("Invalid pattern {pattern}: {e}"))
                    .ok()
            })
            .collect::<Vec<_>>()
    }

    fn build_overrides(&self, strow_source: &Path, config: &Config) -> Vec<(Mode, Regex)> {
        config
            .mode_overrides
            .iter()
            .map(|o| {
                match o
                    .regex
                    .strip_prefix(|c| c == '^' || c == '/')
                    .map_or((o.regex.as_str(), false), |line| (line, true))
                {
                    (line, true) => (
                        o.mode,
                        format!(
                            "^{}/{}/{}",
                            regex::escape(strow_source.display().to_string().as_str()),
                            regex::escape(self.name()),
                            line
                        ),
                    ),
                    (line, false) => (
                        o.mode,
                        format!(
                            "^{}/{}/(.*/)*{}",
                            regex::escape(strow_source.display().to_string().as_str()),
                            regex::escape(self.name()),
                            line
                        ),
                    ),
                }
            })
            .filter_map(|(mode, pattern)| {
                Regex::new(&pattern)
                    .inspect_err(|e| eprintln!("Invalid pattern {pattern}: {e}"))
                    .map(|regex| (mode, regex))
                    .ok()
            })
            .collect::<Vec<_>>()
    }
}

#[derive(Debug)]
pub struct File {
    pub source: PathBuf,
    pub target: PathBuf,
    pub mode: Mode,
}

impl File {
    /// Replaces all `"dot-"` prefixes in all path components that come after `prefix` with `"."`.
    pub fn replace_dot_prefix(self, prefix: &Path) -> Self {
        let mut target = PathBuf::from(prefix);

        let relative_path = self.target.strip_prefix(prefix).expect("strip prefix");

        target.push(Self::replace_prefix(relative_path, "dot-", "."));

        Self {
            source: self.source,
            target,
            mode: self.mode,
        }
    }

    /// Replaces all `"."` prefixes in all path components that come after `prefix` with `"dot-"`.
    pub fn replace_dot(self, prefix: &Path) -> Self {
        let mut target = PathBuf::from(prefix);

        let relative_path = self.target.strip_prefix(prefix).expect("strip prefix");

        target.push(Self::replace_prefix(relative_path, ".", "dot-"));

        Self {
            source: self.source,
            target,
            mode: self.mode,
        }
    }

    fn replace_prefix(input: &Path, prefix: &str, with: &str) -> PathBuf {
        let mut output = PathBuf::new();

        for c in input.components() {
            match c {
                Component::Normal(c) => match c.to_str() {
                    Some(str) => output.push(
                        str.strip_prefix(prefix)
                            .map(|s| Cow::Owned(format!("{with}{s}")))
                            .unwrap_or(Cow::Borrowed(str))
                            .as_ref(),
                    ),
                    None => output.push(c),
                },
                c => output.push(c),
            }
        }

        output
    }
}

#[derive(Debug)]
pub struct FileSet(Vec<File>);

impl FileSet {
    pub fn iter(&self) -> slice::Iter<'_, File> {
        self.0.iter()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl IntoIterator for FileSet {
    type Item = File;
    type IntoIter = vec::IntoIter<File>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

#[derive(Debug, Clone, Parser)]
pub struct Package {
    package: String,
}

impl Package {
    pub fn resolve_dirs<'p>(
        &self,
        source: &'p Path,
        fs: &dyn Filesystem,
    ) -> Vec<ResolvedPackage<'p>> {
        let dir = source.join(&self.package);
        if fs.is_dir(&dir) {
            vec![ResolvedPackage { source, path: dir }]
        } else if fs.is_file(&dir) {
            fs.read_file(&dir)
                .ok()
                .unwrap_or_default()
                .split('\n')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(Package::from)
                .flat_map(|p| p.resolve_dirs(source, fs))
                .collect::<Vec<_>>()
        } else {
            vec![]
        }
    }

    pub fn ensure_dir(
        &self,
        path: &Path,
        filesystem: &mut dyn Filesystem,
    ) -> anyhow::Result<PathBuf> {
        let dir = path.join(&self.package);

        if dir.is_dir() {
            return Ok(dir);
        }

        filesystem
            .create_dir(&dir)
            .with_context(|| format!("Could not create directory {}", dir.display()))
            .map(|()| dir)
    }
}

impl<S> From<S> for Package
where
    S: Into<String>,
{
    fn from(value: S) -> Self {
        Self {
            package: value.into(),
        }
    }
}

impl Display for Package {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        self.package.fmt(f)
    }
}

pub(crate) fn resolve_packages<'p>(
    packages: &[Package],
    source: &'p Path,
    fs: &dyn Filesystem,
) -> anyhow::Result<Vec<ResolvedPackage<'p>>> {
    let mut package_dirs = Vec::with_capacity(packages.len());
    for package in packages {
        let mut dirs = package.resolve_dirs(source, fs);
        if dirs.is_empty() {
            return Err(anyhow!(format!("Package {package} does not exist")));
        }
        package_dirs.append(&mut dirs);
    }
    Ok(package_dirs)
}

pub struct Command {
    command: process::Command,
    path: PathBuf,
}

impl Command {
    pub fn status(&mut self) -> io::Result<process::ExitStatus> {
        self.command.status()
    }

    pub fn spawn(&mut self) -> io::Result<process::Child> {
        self.command.spawn()
    }

    pub fn stdout<T>(&mut self, stdout: T) -> &mut Self
    where
        T: Into<Stdio>,
    {
        self.command.stdout(stdout);
        self
    }
}

impl Display for Command {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.path.display())
    }
}

impl Mode {
    pub fn apply(
        &self,
        source: &Path,
        target: &Path,
        fs: &mut dyn Filesystem,
    ) -> anyhow::Result<()> {
        match self {
            Mode::Symlink => fs.create_symlink(source, target),
            Mode::Hardlink => fs.create_hardlink(source, target),
            Mode::Copy => fs.copy_file(source, target),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigBuilder;
    use crate::env::EnvBuilder;
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::tests_helpers::{Dirs, Tree};
    use insta::{assert_debug_snapshot, assert_snapshot};
    use std::collections::HashMap;
    use std::ffi::OsStr;

    #[test]
    fn test_from_str() {
        let package = Package::from("foo");
        assert_eq!(package.package, "foo".to_string());
    }

    #[test]
    fn test_display() {
        let package = Package::from("foo");
        assert_eq!(format!("{package}"), "foo".to_string());
    }

    #[test]
    fn test_resolve_dir_success() {
        let root = Dirs::new();
        let pkgdir = root.create_source_dir("foo").unwrap();

        let resolved_dir = Package::from("foo").resolve_dirs(&root.source, &PhysicalFilesystem);

        assert_eq!(
            resolved_dir,
            vec![ResolvedPackage {
                source: &root.source,
                path: pkgdir,
            }]
        );
    }

    #[test]
    #[allow(clippy::similar_names)]
    fn test_resolve_dir_metapackage_as_file_success() {
        let root = Dirs::new();

        root.create_source_file("foo", "bar\nbaz").unwrap();
        let bar_dir = root.create_source_dir("bar").unwrap();
        let baz_dir = root.create_source_dir("baz").unwrap();

        let fs = PhysicalFilesystem;

        let resolved_dir = Package::from("foo").resolve_dirs(&root.source, &fs);

        assert_eq!(
            resolved_dir,
            vec![
                ResolvedPackage {
                    source: &root.source,
                    path: bar_dir.canonicalize().unwrap(),
                },
                ResolvedPackage {
                    source: &root.source,
                    path: baz_dir.canonicalize().unwrap(),
                }
            ]
        );
    }

    fn normalize(dirs: &Dirs, file_set: FileSet) -> FileSet {
        FileSet(
            file_set
                .into_iter()
                .map(|f| File {
                    source: f.source.strip_prefix(&dirs.source).unwrap().to_path_buf(),
                    target: f.target.strip_prefix(&dirs.target).unwrap().to_path_buf(),
                    mode: f.mode,
                })
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn test_collect_files() {
        let root = Dirs::new();
        root.create_source_file("package/root-file", "").unwrap();
        root.create_source_file("package/dir/dir-file", "").unwrap();

        let files = Package::from("package")
            .resolve_dirs(&root.source, &PhysicalFilesystem)
            .pop()
            .unwrap()
            .collect_files(
                &EnvBuilder::new(&mut PhysicalFilesystem, &root.source, &root.target).build(),
                &ConfigBuilder::default().build(),
            )
            .unwrap();

        let files = normalize(&root, files);

        assert_debug_snapshot!(files);
    }

    #[test]
    fn test_collect_files_replace_dot_prefix() {
        let root = Dirs::new();
        root.create_source_file("package/dot-root-file", "")
            .unwrap();
        root.create_source_file("package/dot-dir/dot-dir-file", "")
            .unwrap();

        let files = Package::from("package")
            .resolve_dirs(&root.source, &PhysicalFilesystem)
            .pop()
            .unwrap()
            .collect_files(
                &EnvBuilder::new(&mut PhysicalFilesystem, &root.source, &root.target).build(),
                &ConfigBuilder::default().with_dotfiles().build(),
            )
            .unwrap();

        let files = normalize(&root, files);

        assert_debug_snapshot!(files);
    }

    #[test]
    fn test_collect_files_skips_ignored() {
        let root = Dirs::new();
        root.create_source_file("package/file", "").unwrap();
        root.create_source_file("package/ignored-file", "").unwrap();
        root.create_source_file("package/dir/dir-file", "").unwrap();
        root.create_source_file("package/dir/ignored-dir-file", "")
            .unwrap();

        let files = Package::from("package")
            .resolve_dirs(&root.source, &PhysicalFilesystem)
            .pop()
            .unwrap()
            .collect_files(
                &EnvBuilder::new(&mut PhysicalFilesystem, &root.source, &root.target).build(),
                &ConfigBuilder::default()
                    .with_dotfiles()
                    .add_ignore("ignored.*")
                    .build(),
            )
            .unwrap();

        let files = normalize(&root, files);

        assert_debug_snapshot!(files);
    }

    #[test]
    fn test_collect_files_with_configured_mode() {
        let root = Dirs::new();
        root.create_source_file("package/file", "").unwrap();
        root.create_source_file("package/dir/dir-file", "").unwrap();

        let files = Package::from("package")
            .resolve_dirs(&root.source, &PhysicalFilesystem)
            .pop()
            .unwrap()
            .collect_files(
                &EnvBuilder::new(&mut PhysicalFilesystem, &root.source, &root.target).build(),
                &ConfigBuilder::default()
                    .with_dotfiles()
                    .with_mode(Mode::Copy)
                    .build(),
            )
            .unwrap();

        let files = normalize(&root, files);

        assert_debug_snapshot!(files);
    }

    #[test]
    fn test_collect_files_with_overridden_mode() {
        let root = Dirs::new();
        root.create_source_file("package/file", "").unwrap();
        root.create_source_file("package/copied-file", "").unwrap();
        root.create_source_file("package/dir/dir-file", "").unwrap();
        root.create_source_file("package/dir/copied-dir-file", "")
            .unwrap();
        root.create_source_file("package/copied-dir/dir-file", "")
            .unwrap();
        root.create_source_file("package/root-copied-dir/dir-file", "")
            .unwrap();
        root.create_source_file("package/dir/root-copied-dir/dir-file", "")
            .unwrap();

        let files = Package::from("package")
            .resolve_dirs(&root.source, &PhysicalFilesystem)
            .pop()
            .unwrap()
            .collect_files(
                &EnvBuilder::new(&mut PhysicalFilesystem, &root.source, &root.target).build(),
                &ConfigBuilder::default()
                    .with_dotfiles()
                    .add_override(Mode::Copy, "copied.*")
                    .add_override(Mode::Copy, "^root-copied.*")
                    .build(),
            )
            .unwrap();

        let files = normalize(&root, files);

        assert_debug_snapshot!(files);
    }

    #[test]
    fn test_local_config_missing() {
        let root = Dirs::new();
        root.create_source_dir("package").unwrap();

        let package = Package::from("package")
            .resolve_dirs(&root.source, &PhysicalFilesystem)
            .pop()
            .unwrap();

        let config = Config::default();
        let local_config = package.local_config(&PhysicalFilesystem, &config).unwrap();

        assert_eq!(local_config.as_ref(), &config);
    }

    #[test]
    fn test_local_config() {
        let root = Dirs::new();
        root.create_source_file("package/strow.d/config.yml", "mode: copy")
            .unwrap();

        let package = Package::from("package")
            .resolve_dirs(&root.source, &PhysicalFilesystem)
            .pop()
            .unwrap();

        let config = Config::default();
        let local_config = package.local_config(&PhysicalFilesystem, &config).unwrap();

        assert_eq!(
            local_config.as_ref(),
            &ConfigBuilder::default().with_mode(Mode::Copy).build()
        );
    }

    #[test]
    fn test_no_hooks() {
        let root = Dirs::new();
        root.create_source_dir("package").unwrap();

        let mut fs = PhysicalFilesystem;
        let package = Package::from("package")
            .resolve_dirs(&root.source, &fs)
            .pop()
            .unwrap();

        let env = EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        let config = Config::default();

        assert!(package.pre_install(&env, &config).is_none());
        assert!(package.post_install(&env, &config).is_none());
        assert!(package.pre_uninstall(&env, &config).is_none());
        assert!(package.post_uninstall(&env, &config).is_none());
    }

    #[test]
    fn test_pre_install_hook() {
        let root = Dirs::new();
        let hook_path = root
            .create_source_file("package/strow.d/pre_install", "pre_install")
            .unwrap();

        let mut fs = PhysicalFilesystem;
        let package = Package::from("package")
            .resolve_dirs(&root.source, &fs)
            .pop()
            .unwrap();

        let env = EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        let config = Config::default();

        assert!(package.post_install(&env, &config).is_none());
        assert!(package.pre_uninstall(&env, &config).is_none());
        assert!(package.post_uninstall(&env, &config).is_none());

        let hook = package.pre_install(&env, &config).unwrap();
        assert_eq!(hook.path, hook_path);
        assert_eq!(hook.command.get_current_dir().unwrap(), &package.path);
        assert_eq!(hook.command.get_args().len(), 1);
        assert_eq!(
            hook.command.get_args().next().unwrap(),
            env.target.as_os_str()
        );
        let cmd_env = hook
            .command
            .get_envs()
            .map(|(a, b)| (a.to_owned(), b.map(OsStr::to_owned)))
            .collect::<HashMap<_, _>>();
        let env = env
            .hooks_exec_env(&config)
            .into_iter()
            .map(|(a, b)| (a, Some(b)))
            .collect::<HashMap<_, _>>();
        assert_eq!(cmd_env, env);
    }

    #[test]
    fn test_post_install_hook() {
        let root = Dirs::new();
        let hook_path = root
            .create_source_file("package/strow.d/post_install", "post_install")
            .unwrap();

        let mut fs = PhysicalFilesystem;
        let package = Package::from("package")
            .resolve_dirs(&root.source, &fs)
            .pop()
            .unwrap();

        let env = EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        let config = Config::default();

        assert!(package.pre_install(&env, &config).is_none());
        assert!(package.pre_uninstall(&env, &config).is_none());
        assert!(package.post_uninstall(&env, &config).is_none());

        let hook = package.post_install(&env, &config).unwrap();
        assert_eq!(hook.path, hook_path);
        assert_eq!(hook.command.get_current_dir().unwrap(), &package.path);
        assert_eq!(hook.command.get_args().len(), 1);
        assert_eq!(
            hook.command.get_args().next().unwrap(),
            env.target.as_os_str()
        );
        let cmd_env = hook
            .command
            .get_envs()
            .map(|(a, b)| (a.to_owned(), b.map(OsStr::to_owned)))
            .collect::<HashMap<_, _>>();
        let env = env
            .hooks_exec_env(&config)
            .into_iter()
            .map(|(a, b)| (a, Some(b)))
            .collect::<HashMap<_, _>>();
        assert_eq!(cmd_env, env);
    }

    #[test]
    fn test_pre_uninstall_hook() {
        let root = Dirs::new();
        let hook_path = root
            .create_source_file("package/strow.d/pre_uninstall", "pre_uninstall")
            .unwrap();

        let mut fs = PhysicalFilesystem;
        let package = Package::from("package")
            .resolve_dirs(&root.source, &fs)
            .pop()
            .unwrap();

        let env = EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        let config = Config::default();

        assert!(package.pre_install(&env, &config).is_none());
        assert!(package.post_install(&env, &config).is_none());
        assert!(package.post_uninstall(&env, &config).is_none());

        let hook = package.pre_uninstall(&env, &config).unwrap();
        assert_eq!(hook.path, hook_path);
        assert_eq!(hook.command.get_current_dir().unwrap(), &package.path);
        assert_eq!(hook.command.get_args().len(), 1);
        assert_eq!(
            hook.command.get_args().next().unwrap(),
            env.target.as_os_str()
        );
        let cmd_env = hook
            .command
            .get_envs()
            .map(|(a, b)| (a.to_owned(), b.map(OsStr::to_owned)))
            .collect::<HashMap<_, _>>();
        let env = env
            .hooks_exec_env(&config)
            .into_iter()
            .map(|(a, b)| (a, Some(b)))
            .collect::<HashMap<_, _>>();
        assert_eq!(cmd_env, env);
    }

    #[test]
    fn test_post_uninstall_hook() {
        let root = Dirs::new();
        let hook_path = root
            .create_source_file("package/strow.d/post_uninstall", "post_uninstall")
            .unwrap();

        let mut fs = PhysicalFilesystem;
        let package = Package::from("package")
            .resolve_dirs(&root.source, &fs)
            .pop()
            .unwrap();

        let env = EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        let config = Config::default();

        assert!(package.pre_install(&env, &config).is_none());
        assert!(package.post_install(&env, &config).is_none());
        assert!(package.pre_uninstall(&env, &config).is_none());

        let hook = package.post_uninstall(&env, &config).unwrap();
        assert_eq!(hook.path, hook_path);
        assert_eq!(hook.command.get_current_dir().unwrap(), &package.path);
        assert_eq!(hook.command.get_args().len(), 1);
        assert_eq!(
            hook.command.get_args().next().unwrap(),
            env.target.as_os_str()
        );
        let cmd_env = hook
            .command
            .get_envs()
            .map(|(a, b)| (a.to_owned(), b.map(OsStr::to_owned)))
            .collect::<HashMap<_, _>>();
        let env = env
            .hooks_exec_env(&config)
            .into_iter()
            .map(|(a, b)| (a, Some(b)))
            .collect::<HashMap<_, _>>();
        assert_eq!(cmd_env, env);
    }

    #[test]
    fn test_ensure_dir_exists() {
        let root = Dirs::new();
        root.create_source_dir("pkg").unwrap();
        let package = Package::from("pkg");
        assert!(
            package
                .ensure_dir(&root.source, &mut PhysicalFilesystem)
                .is_ok()
        );
        let srcdir = &root.source;
        assert_snapshot!(Tree::new(srcdir).walk(srcdir));
    }

    #[test]
    fn test_ensure_dir_not_exists() {
        let root = Dirs::new();
        let package = Package::from("pkg");
        assert!(
            package
                .ensure_dir(&root.source, &mut PhysicalFilesystem)
                .is_ok()
        );
        let srcdir = &root.source;
        assert_snapshot!(Tree::new(srcdir).walk(srcdir));
    }

    #[test]
    fn test_replace_dot_prefix() {
        let file = File {
            source: PathBuf::from("/dot-source/package/dot-folder/dot-file"),
            target: PathBuf::from("/dot-target/dot-folder/dot-file-dot-something"),
            mode: Mode::Copy,
        }
        .replace_dot_prefix(Path::new("/dot-target"));

        assert_eq!(
            file.target,
            PathBuf::from("/dot-target/.folder/.file-dot-something")
        );
        assert_eq!(
            file.source,
            PathBuf::from("/dot-source/package/dot-folder/dot-file")
        );
        assert_eq!(file.mode, Mode::Copy);
    }
}
