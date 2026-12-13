use anyhow::Context;
use serde::Deserialize;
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
    pub metapackages: Vec<Metapackage>,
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
}

#[cfg(test)]
impl ConfigBuilder {
    #[must_use]
    pub fn build(self) -> Config {
        Config {
            env: Default::default(),
            metapackages: self.metapackages,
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
