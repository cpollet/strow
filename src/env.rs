use crate::filesystem::Filesystem;
use std::env;
use std::path::PathBuf;

pub struct Env<'fs> {
    pub current_dir: Option<PathBuf>,
    pub strow_home: Option<PathBuf>,
    pub home: Option<PathBuf>,
    pub fs: &'fs mut dyn Filesystem,
}

impl<'fs> Env<'fs> {
    pub(crate) fn from_env(fs: &'fs mut dyn Filesystem) -> Self {
        Self {
            current_dir: env::current_dir().ok(),
            strow_home: env::var("STROW_HOME").ok().map(PathBuf::from),
            home: env::var("HOME").ok().map(PathBuf::from),
            fs,
        }
    }
}

#[cfg(test)]
pub struct EnvBuilder<'fs> {
    pub current_dir: Option<PathBuf>,
    pub strow_home: Option<PathBuf>,
    pub home: Option<PathBuf>,
    pub fs: &'fs mut dyn Filesystem,
}

#[cfg(test)]
impl<'fs> EnvBuilder<'fs> {
    pub fn new(fs: &'fs mut dyn Filesystem) -> Self {
        Self {
            current_dir: None,
            strow_home: None,
            home: None,
            fs,
        }
    }

    #[must_use]
    pub fn with_current_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.current_dir = Some(dir.into());
        self
    }

    #[must_use]
    pub fn with_strow_home(mut self, home: impl Into<PathBuf>) -> Self {
        self.strow_home = Some(home.into());
        self
    }

    #[must_use]
    pub fn with_home(mut self, home: impl Into<PathBuf>) -> Self {
        self.home = Some(home.into());
        self
    }

    pub(crate) fn build(self) -> Env<'fs> {
        Env {
            current_dir: self.current_dir,
            strow_home: self.strow_home,
            home: self.home,
            fs: self.fs,
        }
    }
}
