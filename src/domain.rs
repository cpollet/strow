use anyhow::{Context, anyhow};
use clap::Parser;
use std::borrow::Cow;
use std::env;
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
    pub fn resolve_dir(&self) -> anyhow::Result<PathBuf> {
        // we use the explicit source
        self.source
            .as_ref()
            .map(Cow::Borrowed)
            .or_else(|| {
                // if not set, we use STROW_HOME
                env::var("STROW_HOME")
                    .ok()
                    .map(PathBuf::from)
                    .map(Cow::Owned)
            })
            // if not set, we use the current working dir
            .or_else(|| env::current_dir().ok().map(Cow::Owned))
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
    pub fn resolve_dir(&self) -> anyhow::Result<PathBuf> {
        // we use the explicit target
        self.target
            .as_ref()
            .map(Cow::Borrowed)
            .or_else(|| {
                // if not set, we use HOME
                env::var("HOME").ok().map(PathBuf::from).map(Cow::Owned)
            })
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
