use crate::config::Config;
use crate::env::Env;
use crate::filesystem::Filesystem;
use anyhow::{Context, anyhow};
use clap::Parser;
use std::fmt::{Display, Formatter};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Parser)]
pub struct Package {
    package: String,
}

impl Package {
    pub fn as_str(&self) -> &str {
        self.package.as_str()
    }

    pub fn resolve_dirs(&self, path: &Path, fs: &dyn Filesystem, config: &Config) -> Vec<PathBuf> {
        if self.package.starts_with('@') {
            match config
                .get_metapackage(&self.package.as_str()[1..])
                .map(|p| &p.packages)
            {
                Some(packages) => packages
                    .iter()
                    .map(Package::from)
                    .flat_map(|p| p.resolve_dirs(path, fs, config))
                    .collect::<Vec<_>>(),
                None => vec![],
            }
        } else {
            let dir = path.join(&self.package);
            if fs.is_dir(&dir) {
                vec![dir]
            } else if fs.is_file(&dir) {
                fs.read_file(&dir)
                    .ok()
                    .unwrap_or_default()
                    .split('\n')
                    .map(str::trim)
                    .map(|p| path.join(p))
                    .collect::<Vec<_>>()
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
        let mut dirs = package.resolve_dirs(source, env.fs, config);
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

    mod package {
        use super::*;
        use crate::config::{ConfigBuilder, MetapackageBuilder};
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

            let fs = PhysicalFilesystem;
            let config = Config::default();

            let resolved_dir =
                package.resolve_dirs(&tmpdir.path().canonicalize().unwrap(), &fs, &config);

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

            let fs = PhysicalFilesystem;
            let config = ConfigBuilder::default()
                .add_metapackage(
                    MetapackageBuilder::new("foo")
                        .add_package("bar")
                        .add_package("baz"),
                )
                .build();

            let resolved_dir =
                package.resolve_dirs(&tmpdir.path().canonicalize().unwrap(), &fs, &config);

            assert_eq!(
                resolved_dir,
                vec![
                    bardir.canonicalize().unwrap(),
                    bazdir.canonicalize().unwrap()
                ]
            );
        }

        #[test]
        #[allow(clippy::similar_names)]
        fn test_resolve_dir_metapackage_as_file_success() {
            let tmpdir = tempdir().unwrap();

            let package = Package::from("foo");
            fs::write(tmpdir.path().join("foo"), "bar\nbaz").unwrap();

            let bardir = tmpdir.path().join("bar");
            fs::create_dir(&bardir).unwrap();

            let bazdir = tmpdir.path().join("baz");
            fs::create_dir(&bazdir).unwrap();

            let fs = PhysicalFilesystem;
            let config = ConfigBuilder::default().build();

            let resolved_dir =
                package.resolve_dirs(&tmpdir.path().canonicalize().unwrap(), &fs, &config);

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

            let fs = PhysicalFilesystem;
            let config = Config::default();

            let resolved_dir =
                package.resolve_dirs(&tmpdir.path().canonicalize().unwrap(), &fs, &config);

            assert_eq!(resolved_dir, [] as [PathBuf; 0]);
        }
    }
}
