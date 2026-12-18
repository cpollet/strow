use anyhow::Context;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Loads a config from the provided `path`.
///
/// # Errors
/// If the file does not exist or contains invalid YAML, an error is returned.
pub fn load_config<P>(path: P) -> anyhow::Result<Config>
where
    P: AsRef<Path>,
{
    let path = path.as_ref();
    serde_saphyr::from_str(
        fs::read_to_string(path)
            .context(format!("Could not read config file {}", path.display()))?
            .as_str(),
    )
    .context(format!("Could not parse config file {}", path.display()))
}

#[derive(Debug, Default, Deserialize)]
pub struct Config {
    pub env: Env,
    #[serde(default)]
    pub metapackages: Vec<Metapackage>,
    #[serde(default)]
    pub ignores: Vec<String>,
}

impl Config {
    #[must_use]
    pub fn get_metapackage(&self, name: &str) -> Option<&Metapackage> {
        self.metapackages.iter().find(|x| x.name == name)
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct Env {
    pub strow_home: Option<String>,
    pub home: Option<String>,
    #[serde(flatten)]
    pub other: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct Metapackage {
    pub name: String,
    pub packages: Vec<String>,
}

#[cfg(test)]
#[derive(Default)]
pub struct ConfigBuilder {
    metapackages: Vec<Metapackage>,
    env: Env,
    ignores: Vec<String>,
}

#[cfg(test)]
impl ConfigBuilder {
    #[must_use]
    pub fn build(self) -> Config {
        Config {
            env: self.env,
            metapackages: self.metapackages,
            ignores: self.ignores,
        }
    }

    #[must_use]
    pub fn add_metapackage<M>(mut self, metapackage: M) -> Self
    where
        M: Into<Metapackage>,
    {
        self.metapackages.push(metapackage.into());
        self
    }

    #[must_use]
    pub fn add_ignore<S>(mut self, ignore: S) -> Self
    where
        S: Into<String>,
    {
        self.ignores.push(ignore.into());
        self
    }

    #[must_use]
    pub fn with_env<E>(mut self, env: E) -> Self
    where
        E: Into<Env>,
    {
        self.env = env.into();
        self
    }
}

#[cfg(test)]
pub struct MetapackageBuilder {
    name: String,
    packages: Vec<String>,
}

#[cfg(test)]
impl MetapackageBuilder {
    pub fn new<S>(name: S) -> Self
    where
        S: Into<String>,
    {
        Self {
            name: name.into(),
            packages: vec![],
        }
    }

    #[must_use]
    pub fn build(self) -> Metapackage {
        Metapackage {
            name: self.name,
            packages: self.packages,
        }
    }

    #[must_use]
    pub fn add_package<S>(mut self, package: S) -> Self
    where
        S: Into<String>,
    {
        self.packages.push(package.into());
        self
    }
}

#[cfg(test)]
impl From<MetapackageBuilder> for Metapackage {
    fn from(builder: MetapackageBuilder) -> Self {
        builder.build()
    }
}

#[cfg(test)]
#[derive(Default, Debug)]
pub struct EnvBuilder {
    strow_home: Option<String>,
    home: Option<String>,
    other: HashMap<String, String>,
}

#[cfg(test)]
impl EnvBuilder {
    #[must_use]
    pub fn add_env(mut self, name: &str, value: &str) -> Self {
        self.other.insert(name.into(), value.into());
        self
    }

    #[must_use]
    pub fn build(self) -> Env {
        Env {
            strow_home: self.strow_home,
            home: self.home,
            other: self.other,
        }
    }
}

#[cfg(test)]
impl From<EnvBuilder> for Env {
    fn from(builder: EnvBuilder) -> Env {
        builder.build()
    }
}
