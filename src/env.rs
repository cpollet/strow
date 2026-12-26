use crate::config::Config;
use crate::filesystem::Filesystem;
use anyhow::anyhow;
use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt::{Debug, Formatter};
use std::path::{Path, PathBuf};
use std::{env, fmt};

pub struct Env<'fs, 'cli> {
    pub strow_home: PathBuf,
    pub home: PathBuf,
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
        let strow_home = source
            .or_else(|| {
                config
                    .env
                    .as_ref()
                    .and_then(|e| e.strow_home.as_ref())
                    .map(PathBuf::from)
            })
            .or_else(|| env::var("STROW_HOME").ok().map(PathBuf::from))
            .or_else(|| env::current_dir().ok())
            .and_then(|s| s.canonicalize().ok())
            .ok_or(anyhow!("Could not determine source directory."))?;

        let home = target
            .or_else(|| {
                config
                    .env
                    .as_ref()
                    .and_then(|e| e.home.as_ref())
                    .map(PathBuf::from)
            })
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
            strow_home,
            home,
            fs,
            cli_env,
        })
    }

    pub(crate) fn hooks_exec_env(&self, config: &Config) -> Vec<(OsString, OsString)> {
        let mut env = HashMap::<OsString, OsString>::from_iter([
            ("STROW_HOME".into(), self.strow_home.as_os_str().into()),
            ("STROW_TARGET".into(), self.home.as_os_str().into()),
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

        if let Some(config_env) = config.env.as_ref() {
            config_env
                .other
                .iter()
                .map(|(k, v)| (format!("STROW_{}", k.to_uppercase()).into(), v.into()))
                .for_each(|(key, val)| {
                    env.insert(key, val);
                });
        }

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
        struct EnvDebug<'a> {
            pub strow_home: &'a Path,
            pub home: &'a Path,
            pub cli_env: &'a [(&'a str, &'a str)],
        }
        fmt::Debug::fmt(
            &EnvDebug {
                strow_home: &self.strow_home,
                home: &self.home,
                cli_env: &self.cli_env,
            },
            f,
        )
    }
}

#[cfg(test)]
pub struct EnvBuilder<'fs, 'cli> {
    strow_home: PathBuf,
    home: PathBuf,
    fs: &'fs mut dyn Filesystem,
    cli_env: Vec<(&'cli str, &'cli str)>,
}

#[cfg(test)]
impl<'fs, 'cli> EnvBuilder<'fs, 'cli> {
    pub fn new(fs: &'fs mut dyn Filesystem, strow_home: &Path, home: &Path) -> Self {
        Self {
            strow_home: strow_home.into(),
            home: home.into(),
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
            strow_home: self.strow_home,
            home: self.home,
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
        assert_eq!(env.strow_home, source.path().canonicalize().unwrap());
        assert_eq!(env.home, target.path().canonicalize().unwrap());
    }

    #[test]
    fn test_new_from_env() {
        let mut fs = NoopFilesystem;
        let config = Config::default();

        let env = Env::new(&mut fs, &config, None, None, &[]).unwrap();
        assert_eq!(
            env.strow_home,
            env::current_dir().unwrap().canonicalize().unwrap()
        );
        assert_eq!(env.home, env::home_dir().unwrap().canonicalize().unwrap());
    }
}
