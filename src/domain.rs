use crate::Env;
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

    pub fn resolve_dir(&self, path: &Path, filesystem: &mut dyn Filesystem) -> Option<PathBuf> {
        let dir = path.join(&self.package);
        if filesystem.is_dir(path) {
            Some(dir)
        } else {
            None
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

impl From<&str> for Package {
    fn from(value: &str) -> Self {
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
    filesystem: &mut dyn Filesystem,
) -> anyhow::Result<Vec<PathBuf>> {
    let mut package_dirs = Vec::with_capacity(packages.len());
    for package in packages {
        match package.resolve_dir(source, filesystem) {
            Some(package_dir) => package_dirs.push(package_dir),
            None => {
                return Err(anyhow!(format!("Package {package} does not exist")));
            }
        }
    }
    Ok(package_dirs)
}

#[cfg(test)]
mod tests {
    use super::*;

    mod source {
        use super::*;
        use crate::EnvBuilder;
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
        use crate::EnvBuilder;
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

            let resolved_dir = package
                .resolve_dir(
                    &tmpdir.path().canonicalize().unwrap(),
                    &mut PhysicalFilesystem,
                )
                .unwrap();

            assert_eq!(resolved_dir, pkgdir.canonicalize().unwrap());
        }
    }
}
