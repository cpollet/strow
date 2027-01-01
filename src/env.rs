use crate::config::Config;
use crate::filesystem::Filesystem;
use anyhow::anyhow;
use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt::{Debug, Formatter};
use std::path::{Path, PathBuf};
use std::{env, fmt};

pub struct Env<'fs, 'cli> {
    pub source: PathBuf,
    pub target: PathBuf,
    pub fs: &'fs mut dyn Filesystem,
    pub cli_env: Vec<(&'cli str, &'cli str)>,
}

impl<'fs, 'cli> Env<'fs, 'cli> {
    pub(crate) fn new(
        fs: &'fs mut dyn Filesystem,
        config: &Config,
        source: Option<PathBuf>,
        target: Option<PathBuf>,
        env: &'cli [String],
    ) -> anyhow::Result<Self> {
        let source = source
            .or_else(|| config.env.source.as_ref().map(PathBuf::from))
            .or_else(|| env::var("STROW_SOURCE").ok().map(PathBuf::from))
            .or_else(|| env::current_dir().ok())
            .and_then(|s| s.canonicalize().ok())
            .ok_or(anyhow!("Could not determine source directory."))?;

        let target = target
            .or_else(|| config.env.target.as_ref().map(PathBuf::from))
            .or_else(|| env::var("STROW_TARGET").ok().map(PathBuf::from))
            .or_else(env::home_dir)
            .and_then(|s| s.canonicalize().ok())
            .ok_or(anyhow!("Could not determine target directory."))?;

        let cli_env = env
            .iter()
            .map(|env| env.splitn(2, '='))
            .map(|mut a| (a.next(), a.next()))
            .filter_map(|(a, b)| match (a, b) {
                (Some(a), Some(b)) => Some((a, b)),
                _ => None,
            })
            .collect::<Vec<(&str, &str)>>();

        Ok(Self {
            source,
            target,
            fs,
            cli_env,
        })
    }

    pub(crate) fn hooks_exec_env(&self, config: &Config) -> Vec<(OsString, OsString)> {
        let mut env = HashMap::<OsString, OsString>::from_iter([
            ("STROW_SOURCE".into(), self.source.as_os_str().into()),
            ("STROW_TARGET".into(), self.target.as_os_str().into()),
            (
                "STROW_HOSTNAME".into(),
                whoami::hostname().expect("hostname is ASCII").into(),
            ),
            (
                "STROW_PLATFORM".into(),
                whoami::platform().to_string().into(),
            ),
            (
                "STROW_DISTRO".into(),
                whoami::distro().as_deref().unwrap_or("UNKNOWN").into(),
            ),
            (
                "STROW_DESKTOP_ENV".into(),
                whoami::distro().as_deref().unwrap_or("UNKNOWN").into(),
            ),
            ("STROW_ARCH".into(), whoami::cpu_arch().to_string().into()),
        ]);

        config
            .env
            .other
            .iter()
            .map(|(k, v)| (format!("STROW_{}", k.to_uppercase()).into(), v.into()))
            .for_each(|(key, val)| {
                env.insert(key, val);
            });

        self.cli_env
            .iter()
            .map(|(k, v)| (format!("STROW_{}", k.to_uppercase()).into(), v.into()))
            .for_each(|(key, val)| {
                env.insert(key, val);
            });

        env.drain().collect()
    }
}

impl Debug for Env<'_, '_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        #[derive(Debug)]
        #[allow(unused)]
        struct EnvDebug<'a> {
            pub source: &'a Path,
            pub target: &'a Path,
            pub cli_env: &'a [(&'a str, &'a str)],
        }
        fmt::Debug::fmt(
            &EnvDebug {
                source: &self.source,
                target: &self.target,
                cli_env: &self.cli_env,
            },
            f,
        )
    }
}

#[cfg(test)]
pub struct EnvBuilder<'fs, 'cli> {
    source: PathBuf,
    target: PathBuf,
    fs: &'fs mut dyn Filesystem,
    cli_env: Vec<(&'cli str, &'cli str)>,
}

#[cfg(test)]
impl<'fs, 'cli> EnvBuilder<'fs, 'cli> {
    pub fn new(fs: &'fs mut dyn Filesystem, source: &Path, target: &Path) -> Self {
        Self {
            source: source.into(),
            target: target.into(),
            fs,
            cli_env: Vec::new(),
        }
    }

    #[must_use]
    pub fn add_cli_env(mut self, var: &'cli str, val: &'cli str) -> Self {
        self.cli_env.push((var, val));
        self
    }

    #[must_use]
    pub fn build(self) -> Env<'fs, 'cli> {
        Env {
            source: self.source,
            target: self.target,
            fs: self.fs,
            cli_env: self.cli_env,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filesystem::noop::NoopFilesystem;
    use tempfile::tempdir;

    #[test]
    fn test_new_from_params() {
        let source = tempdir().unwrap();
        let target = tempdir().unwrap();

        let mut fs = NoopFilesystem;
        let config = Config::default();
        let env = Env::new(
            &mut fs,
            &config,
            Some(PathBuf::from(source.path())),
            Some(PathBuf::from(target.path())),
            &[],
        )
        .unwrap();
        assert_eq!(env.source, source.path().canonicalize().unwrap());
        assert_eq!(env.target, target.path().canonicalize().unwrap());
    }

    #[test]
    fn test_new_from_env() {
        let mut fs = NoopFilesystem;
        let config = Config::default();

        let env = Env::new(&mut fs, &config, None, None, &[]).unwrap();
        assert_eq!(
            env.source,
            env::current_dir().unwrap().canonicalize().unwrap()
        );
        assert_eq!(env.target, env::home_dir().unwrap().canonicalize().unwrap());
    }
}
