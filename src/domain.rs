use crate::config::Config;
use crate::env::Env;
use crate::filesystem::Filesystem;
use anyhow::{Context, anyhow};
use clap::Parser;
use std::fmt::{Display, Formatter};
use std::path::{Path, PathBuf};

pub trait ResolveDir {
    fn resolve_dir(&self, env: &Env) -> anyhow::Result<PathBuf>;
}

#[derive(Debug, Clone, Default, Parser)]
pub struct Source {
    source: PathBuf,
}

impl<P: AsRef<Path>> From<P> for Source {
    fn from(value: P) -> Self {
        Self {
            source: value.as_ref().into(),
        }
    }
}

impl ResolveDir for Option<&Source> {
    fn resolve_dir(&self, env: &Env) -> anyhow::Result<PathBuf> {
        self
            // we use the explicit target
            .map(|s| &s.source)
            // if not set, we use STROW_HOME
            .or(env.strow_home.as_ref())
            // if not set, we use the current working dir
            .or(env.current_dir.as_ref())
            .map_or_else(
                || Err(anyhow!("Could not determine source directory.")),
                |path| {
                    path.canonicalize()
                        .with_context(|| format!("Source path {} is not valid", path.display()))
                },
            )
    }
}

#[derive(Debug, Clone, Parser)]
pub struct Target {
    target: PathBuf,
}

impl<P: AsRef<Path>> From<P> for Target {
    fn from(value: P) -> Self {
        Self {
            target: value.as_ref().into(),
        }
    }
}

impl ResolveDir for Option<&Target> {
    fn resolve_dir(&self, env: &Env) -> anyhow::Result<PathBuf> {
        self
            // we use the explicit target
            .map(|t| &t.target)
            // if not set, we use HOME
            .or(env.home.as_ref())
            .map_or_else(
                || Err(anyhow!("Could not determine target directory.")),
                |path| {
                    path.canonicalize()
                        .with_context(|| format!("Target path {} is not valid", path.display()))
                },
            )
    }
}

#[derive(Debug, Clone, Parser)]
pub struct Package {
    package: String,
}

impl Package {
    pub fn as_str(&self) -> &str {
        self.package.as_str()
    }

    pub fn resolve_dirs(&self, path: &Path, env: &Env, config: &Config) -> Vec<PathBuf> {
        if self.package.starts_with('@') {
            match config
                .get_metapackage(&self.package.as_str()[1..])
                .map(|p| &p.packages)
            {
                Some(packages) => packages
                    .iter()
                    .map(Package::from)
                    .flat_map(|p| p.resolve_dirs(path, env, config))
                    .collect::<Vec<_>>(),
                None => vec![],
            }
        } else {
            let dir = path.join(&self.package);
            if env.fs.is_dir(path) {
                vec![dir]
            } else {
                vec![]
            }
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

pub(crate) fn resolve_packages(
    packages: &[Package],
    source: &Path,
    env: &Env,
    config: &Config,
) -> anyhow::Result<Vec<PathBuf>> {
    let mut package_dirs = Vec::with_capacity(packages.len());
    for package in packages {
        let mut dirs = package.resolve_dirs(source, env, config);
        if dirs.is_empty() {
            return Err(anyhow!(format!("Package {package} does not exist")));
        }
        package_dirs.append(&mut dirs);
    }
    Ok(package_dirs)
}

#[cfg(test)]
mod tests {
    use super::*;

    mod source {
        use super::*;
        use crate::env::EnvBuilder;
        use crate::filesystem::physical::PhysicalFilesystem;
        use crate::filesystem::recording::RecordingFilesystem;
        use tempfile::tempdir;

        #[test]
        fn test_from_str() {
            let source = Source::from("foo");
            assert_eq!(source.source, PathBuf::from("foo"));
        }

        #[test]
        fn test_some_resolve_dir_success() {
            let tmpdir = tempdir().unwrap();
            let source = Some(Source::from(tmpdir.path().to_str().unwrap()));
            let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
            let resolved_dir = source
                .as_ref()
                .resolve_dir(&EnvBuilder::new(&mut fs).build())
                .unwrap();
            assert_eq!(resolved_dir, tmpdir.path().canonicalize().unwrap());
        }

        #[test]
        fn test_none_strow_home_resolve_dir_success() {
            let tmpdir = tempdir().unwrap();
            let source: Option<Source> = None;
            let mut fs = RecordingFilesystem::from(PhysicalFilesystem);

            let resolved_dir = source
                .as_ref()
                .resolve_dir(
                    &EnvBuilder::new(&mut fs)
                        .with_strow_home(tmpdir.path())
                        .build(),
                )
                .unwrap();
            assert_eq!(resolved_dir, tmpdir.path().canonicalize().unwrap());
        }

        #[test]
        fn test_none_cwd_resolve_dir_success() {
            let tmpdir = tempdir().unwrap();
            let source: Option<Source> = None;
            let mut fs = RecordingFilesystem::from(PhysicalFilesystem);

            let resolved_dir = source
                .as_ref()
                .resolve_dir(
                    &EnvBuilder::new(&mut fs)
                        .with_current_dir(tmpdir.path())
                        .build(),
                )
                .unwrap();
            assert_eq!(resolved_dir, tmpdir.path().canonicalize().unwrap());
        }

        #[test]
        fn test_resolve_dir_failure() {
            let source: Option<Source> = None;
            let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
            let resolved_dir = source
                .as_ref()
                .resolve_dir(&EnvBuilder::new(&mut fs).build());
            assert!(resolved_dir.is_err());
        }
    }

    mod target {
        use super::*;
        use crate::env::EnvBuilder;
        use crate::filesystem::physical::PhysicalFilesystem;
        use crate::filesystem::recording::RecordingFilesystem;
        use tempfile::tempdir;

        #[test]
        fn test_from_str() {
            let target = Target::from("foo");
            assert_eq!(target.target, PathBuf::from("foo"));
        }

        #[test]
        fn test_resolve_dir_success() {
            let tmpdir = tempdir().unwrap();
            let target = Some(Target::from(tmpdir.path().to_str().unwrap()));
            let mut fs = RecordingFilesystem::from(PhysicalFilesystem);

            let resolved_dir = target
                .as_ref()
                .resolve_dir(&EnvBuilder::new(&mut fs).build())
                .unwrap();
            assert_eq!(resolved_dir, tmpdir.path().canonicalize().unwrap());
        }

        #[test]
        fn test_none_home_resolve_dir_success() {
            let tmpdir = tempdir().unwrap();
            let target: Option<Target> = None;
            let mut fs = RecordingFilesystem::from(PhysicalFilesystem);

            let resolved_dir = target
                .as_ref()
                .resolve_dir(&EnvBuilder::new(&mut fs).with_home(tmpdir.path()).build())
                .unwrap();
            assert_eq!(resolved_dir, tmpdir.path().canonicalize().unwrap());
        }

        #[test]
        fn test_resolve_dir_failure() {
            let target: Option<Target> = None;
            let mut fs = RecordingFilesystem::from(PhysicalFilesystem);

            let resolved_dir = target
                .as_ref()
                .resolve_dir(&EnvBuilder::new(&mut fs).build());
            assert!(resolved_dir.is_err());
        }
    }

    mod package {
        use super::*;
        use crate::config::{ConfigBuilder, MetapackageBuilder};
        use crate::env::EnvBuilder;
        use crate::filesystem::physical::PhysicalFilesystem;
        use std::fs;
        use tempfile::tempdir;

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
            let tmpdir = tempdir().unwrap();
            let package = Package::from("foo");
            let pkgdir = tmpdir.path().join(&package.package);
            fs::create_dir(&pkgdir).unwrap();

            let mut fs = PhysicalFilesystem;
            let env = EnvBuilder::new(&mut fs).build();

            let resolved_dir = package.resolve_dirs(
                &tmpdir.path().canonicalize().unwrap(),
                &env,
                &Config::default(),
            );

            assert_eq!(resolved_dir, vec![pkgdir.canonicalize().unwrap()]);
        }

        #[test]
        #[allow(clippy::similar_names)]
        fn test_resolve_dir_metapackage_success() {
            let tmpdir = tempdir().unwrap();
            let package = Package::from("@foo");
            let bardir = tmpdir.path().join("bar");
            fs::create_dir(&bardir).unwrap();
            let bazdir = tmpdir.path().join("baz");
            fs::create_dir(&bazdir).unwrap();

            let mut fs = PhysicalFilesystem;
            let env = EnvBuilder::new(&mut fs).build();
            let config = ConfigBuilder::default()
                .add_metapackage(
                    MetapackageBuilder::new("foo")
                        .add_package("bar")
                        .add_package("baz"),
                )
                .build();

            let resolved_dir =
                package.resolve_dirs(&tmpdir.path().canonicalize().unwrap(), &env, &config);

            assert_eq!(
                resolved_dir,
                vec![
                    bardir.canonicalize().unwrap(),
                    bazdir.canonicalize().unwrap()
                ]
            );
        }

        #[test]
        fn test_resolve_dir_metapackage_invalid() {
            let tmpdir = tempdir().unwrap();
            let package = Package::from("@foo");

            let mut fs = PhysicalFilesystem;
            let env = EnvBuilder::new(&mut fs).build();
            let config = Config::default();

            let resolved_dir =
                package.resolve_dirs(&tmpdir.path().canonicalize().unwrap(), &env, &config);

            assert_eq!(resolved_dir, [] as [PathBuf; 0]);
        }
    }
}
