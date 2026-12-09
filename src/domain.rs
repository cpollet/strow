use crate::Env;
use anyhow::{Context, anyhow};
use clap::Parser;
use std::fmt::{Display, Formatter};
use std::fs;
use std::path::{Path, PathBuf};

pub trait ResolveDir {
    fn resolve_dir<O, E>(&self, env: &Env<O, E>) -> anyhow::Result<PathBuf>;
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
    fn resolve_dir<O, E>(&self, env: &Env<O, E>) -> anyhow::Result<PathBuf> {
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
    fn resolve_dir<O, E>(&self, env: &Env<O, E>) -> anyhow::Result<PathBuf> {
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
    pub fn resolve_dir(&self, path: &Path) -> Option<PathBuf> {
        let dir = path.join(&self.package);
        if dir.is_dir() { Some(dir) } else { None }
    }

    pub fn ensure_dir(&self, path: &Path) -> anyhow::Result<PathBuf> {
        let dir = path.join(&self.package);

        if !dir.exists() {
            return fs::create_dir_all(&dir)
                .with_context(|| format!("Could not create directory {}", dir.display()))
                .map(|()| dir);
        }

        if dir.is_dir() {
            return Ok(dir);
        }

        anyhow::bail!("Package {} is not a directory", path.display())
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
) -> anyhow::Result<Vec<PathBuf>> {
    let mut package_dirs = Vec::with_capacity(packages.len());
    for package in packages {
        match package.resolve_dir(source) {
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
            let resolved_dir = source.as_ref().resolve_dir(&Env::empty()).unwrap();
            assert_eq!(resolved_dir, tmpdir.path().canonicalize().unwrap());
        }

        #[test]
        fn test_none_strow_home_resolve_dir_success() {
            let tmpdir = tempdir().unwrap();
            let source: Option<Source> = None;

            let resolved_dir = source
                .as_ref()
                .resolve_dir(&Env::from_str(
                    None,
                    Some(tmpdir.path().to_str().unwrap()),
                    None,
                ))
                .unwrap();
            assert_eq!(resolved_dir, tmpdir.path().canonicalize().unwrap());
        }

        #[test]
        fn test_none_cwd_resolve_dir_success() {
            let tmpdir = tempdir().unwrap();
            let source: Option<Source> = None;

            let resolved_dir = source
                .as_ref()
                .resolve_dir(&Env::from_str(
                    Some(tmpdir.path().to_str().unwrap()),
                    None,
                    None,
                ))
                .unwrap();
            assert_eq!(resolved_dir, tmpdir.path().canonicalize().unwrap());
        }

        #[test]
        fn test_resolve_dir_failure() {
            let source: Option<Source> = None;
            let resolved_dir = source.as_ref().resolve_dir(&Env::empty());
            assert!(resolved_dir.is_err());
        }
    }

    mod target {
        use super::*;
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
            let resolved_dir = target.as_ref().resolve_dir(&Env::empty()).unwrap();
            assert_eq!(resolved_dir, tmpdir.path().canonicalize().unwrap());
        }

        #[test]
        fn test_none_home_resolve_dir_success() {
            let tmpdir = tempdir().unwrap();
            let target: Option<Target> = None;

            let resolved_dir = target
                .as_ref()
                .resolve_dir(&Env::from_str(
                    None,
                    None,
                    Some(tmpdir.path().to_str().unwrap()),
                ))
                .unwrap();
            assert_eq!(resolved_dir, tmpdir.path().canonicalize().unwrap());
        }

        #[test]
        fn test_resolve_dir_failure() {
            let target: Option<Target> = None;
            let resolved_dir = target.as_ref().resolve_dir(&Env::empty());
            assert!(resolved_dir.is_err());
        }
    }

    mod package {
        use super::*;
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
                .resolve_dir(&tmpdir.path().canonicalize().unwrap())
                .unwrap();

            assert_eq!(resolved_dir, pkgdir.canonicalize().unwrap());
        }
    }
}
