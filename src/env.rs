use crate::config::Config;
use crate::filesystem::Filesystem;
use anyhow::anyhow;
use std::env;
use std::path::PathBuf;

pub struct Env<'fs> {
    pub strow_home: PathBuf,
    pub home: PathBuf,
    pub fs: &'fs mut dyn Filesystem,
}

impl<'fs> Env<'fs> {
    pub(crate) fn new(
        fs: &'fs mut dyn Filesystem,
        config: &Config,
        source: Option<PathBuf>,
        target: Option<PathBuf>,
    ) -> anyhow::Result<Self> {
        let strow_home = source
            .or_else(|| config.env.strow_home.as_ref().map(PathBuf::from))
            .or_else(|| env::var("STROW_HOME").ok().map(PathBuf::from))
            .or_else(|| env::current_dir().ok())
            .and_then(|s| s.canonicalize().ok())
            .ok_or(anyhow!("Could not determine source directory."))?;

        let home = target
            .or_else(|| config.env.home.as_ref().map(PathBuf::from))
            .or_else(env::home_dir)
            .and_then(|s| s.canonicalize().ok())
            .ok_or(anyhow!("Could not determine target directory."))?;

        Ok(Self {
            strow_home,
            home,
            fs,
        })
    }

    pub(crate) fn new_static_paths(
        fs: &'fs mut dyn Filesystem,
        strow_home: PathBuf,
        home: PathBuf,
    ) -> Self {
        Self {
            strow_home,
            home,
            fs,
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
        )
        .unwrap();
        assert_eq!(env.strow_home, source.path().canonicalize().unwrap());
        assert_eq!(env.home, target.path().canonicalize().unwrap());
    }

    #[test]
    fn test_new_from_env() {
        let mut fs = NoopFilesystem;
        let config = Config::default();

        let env = Env::new(&mut fs, &config, None, None).unwrap();
        assert_eq!(
            env.strow_home,
            env::current_dir().unwrap().canonicalize().unwrap()
        );
        assert_eq!(env.home, env::home_dir().unwrap().canonicalize().unwrap());
    }
}
