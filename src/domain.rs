use crate::Env;
use anyhow::{Context, anyhow};
use clap::Parser;
use std::fmt::{Display, Formatter};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Parser)]
pub struct Source {
    source: Option<PathBuf>,
}

impl From<&str> for Source {
    fn from(value: &str) -> Self {
        Self {
            source: Some(PathBuf::from(value)),
        }
    }
}

impl Source {
    pub fn none() -> Self {
        Self { source: None }
    }

    pub fn resolve_dir<O, E>(&self, env: &Env<O, E>) -> anyhow::Result<PathBuf> {
        // we use the explicit source
        self.source
            .as_ref()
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
    target: Option<PathBuf>,
}

impl From<&str> for Target {
    fn from(value: &str) -> Self {
        Self {
            target: Some(PathBuf::from(value)),
        }
    }
}

impl Target {
    pub fn none() -> Self {
        Self { target: None }
    }

    pub fn resolve_dir<O, E>(&self, env: &Env<O, E>) -> anyhow::Result<PathBuf> {
        // we use the explicit target
        self.target
            .as_ref()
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
    use tempfile::TempDir;

    mod source {
        use super::*;
        use tempfile::tempdir;

        impl From<&TempDir> for Source {
            fn from(value: &TempDir) -> Self {
                Self {
                    source: Some(value.path().canonicalize().unwrap()),
                }
            }
        }

        #[test]
        fn test_from_str() {
            let source = Source::from("foo");
            assert_eq!(source.source, Some(PathBuf::from("foo")));
        }

        #[test]
        fn test_some_resolve_dir_success() {
            let tmpdir = tempdir().unwrap();
            let source = Source::from(tmpdir.path().to_str().unwrap());
            let resolved_dir = source.resolve_dir(&Env::empty()).unwrap();
            assert_eq!(resolved_dir, tmpdir.path().canonicalize().unwrap());
        }

        #[test]
        fn test_none_strow_home_resolve_dir_success() {
            let tmpdir = tempdir().unwrap();
            let source = Source::none();

            let resolved_dir = source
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
            let source = Source::none();

            let resolved_dir = source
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
            let source = Source::none();
            let resolved_dir = source.resolve_dir(&Env::empty());
            assert!(resolved_dir.is_err());
        }
    }

    mod target {
        use super::*;
        use tempfile::tempdir;

        impl From<&TempDir> for Target {
            fn from(value: &TempDir) -> Self {
                Self {
                    target: Some(value.path().canonicalize().unwrap()),
                }
            }
        }

        #[test]
        fn test_from_str() {
            let target = Target::from("foo");
            assert_eq!(target.target, Some(PathBuf::from("foo")));
        }

        #[test]
        fn test_resolve_dir_success() {
            let tmpdir = tempdir().unwrap();
            let target = Target::from(tmpdir.path().to_str().unwrap());
            let resolved_dir = target.resolve_dir(&Env::empty()).unwrap();
            assert_eq!(resolved_dir, tmpdir.path().canonicalize().unwrap());
        }

        #[test]
        fn test_none_home_resolve_dir_success() {
            let tmpdir = tempdir().unwrap();
            let target = Target::none();

            let resolved_dir = target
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
            let target = Target::none();
            let resolved_dir = target.resolve_dir(&Env::empty());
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
