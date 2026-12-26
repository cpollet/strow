use anyhow::Context;
use serde::Deserialize;
use std::borrow::Cow;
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

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
pub struct Config {
    pub env: Option<Env>,
    #[serde(default)]
    pub ignores: Vec<String>,
    pub mode: Option<Mode>,
}

impl Config {
    #[must_use]
    pub fn merge_into(mut self, other: &Self) -> Self {
        if self.env.as_ref().is_some_and(|env| env.home.is_some()) {
            eprintln!("WARNING: cannot override env.home, ignoring");
        }
        if self
            .env
            .as_ref()
            .is_some_and(|env| env.strow_home.is_some())
        {
            eprintln!("WARNING: cannot override env.strow_home, ignoring");
        }

        let mut ignores = Vec::with_capacity(self.ignores.len() + other.ignores.len());
        other.ignores.iter().for_each(|i| ignores.push(i.clone()));
        ignores.append(&mut self.ignores);
        self.ignores = ignores;

        let env_map = self.env.map(|e| e.other).unwrap_or_default();
        let other_env_map = other
            .env
            .as_ref()
            .map(|env| Cow::Borrowed(&env.other))
            .unwrap_or_default();

        let mut final_map = HashMap::with_capacity(env_map.len() + other_env_map.len());
        for (k, v) in other_env_map.iter() {
            final_map.insert(k.clone(), v.clone());
        }
        for (k, v) in &env_map {
            final_map.insert(k.clone(), v.clone());
        }

        self.env = Some(Env {
            strow_home: other.env.as_ref().and_then(|e| e.strow_home.clone()),
            home: other.env.as_ref().and_then(|e| e.home.clone()),
            other: final_map,
        });

        self
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
pub struct Env {
    pub strow_home: Option<String>,
    pub home: Option<String>,
    #[serde(flatten)]
    pub other: HashMap<String, String>,
}

#[derive(Deserialize, Default, Debug, Copy, Clone, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Symlink,
    Hardlink,
    Copy,
}

#[cfg(test)]
#[derive(Default)]
pub struct ConfigBuilder {
    env: Env,
    ignores: Vec<String>,
    mode: Option<Mode>,
}

#[cfg(test)]
impl ConfigBuilder {
    #[must_use]
    pub fn build(self) -> Config {
        Config {
            mode: self.mode,
            env: Some(self.env),
            ignores: self.ignores,
        }
    }

    #[must_use]
    pub fn with_env<E>(mut self, env: E) -> Self
    where
        E: Into<Env>,
    {
        self.env = env.into();
        self
    }

    #[must_use]
    pub fn with_mode(mut self, mode: Mode) -> Self {
        self.mode = Some(mode);
        self
    }

    #[must_use]
    pub fn add_ignore(mut self, ignore: &str) -> Self {
        self.ignores.push(ignore.to_string());
        self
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
    pub fn with_home(mut self, home: &str) -> Self {
        self.home = Some(home.to_owned());
        self
    }

    #[must_use]
    pub fn with_strow_home(mut self, strow_home: &str) -> Self {
        self.strow_home = Some(strow_home.to_owned());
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

#[cfg(test)]
mod tests {
    use super::*;
    use insta::assert_debug_snapshot;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_load_config() {
        let tempdir = tempdir().unwrap();
        let file = tempdir.path().join("config.yml");
        fs::write(
            &file,
            r#"
env:
  strow_home: playground/dotfiles
  home: playground/home
  cfg_custom: "from config file"
ignores:
  - .*\.tmpl
        "#,
        )
        .unwrap();

        assert_debug_snapshot!(load_config(&file).unwrap());
    }

    #[test]
    fn test_merge_into() {
        let c1 = ConfigBuilder::default()
            .with_env(
                EnvBuilder::default()
                    .with_strow_home("strow_home")
                    .with_home("home")
                    .add_env("c1_name", "c1_val")
                    .add_env("name", "val"),
            )
            .add_ignore("c1_ignore")
            .with_mode(Mode::Symlink)
            .build();

        let c2 = ConfigBuilder::default()
            .with_env(
                EnvBuilder::default()
                    .add_env("c2_name", "c2_val")
                    .add_env("name", "new_val"),
            )
            .add_ignore("c2_ignore")
            .with_mode(Mode::Copy)
            .build();

        let res = c2.merge_into(&c1);

        assert_eq!(
            res,
            ConfigBuilder::default()
                .with_env(
                    EnvBuilder::default()
                        .with_strow_home("strow_home")
                        .with_home("home")
                        .add_env("c1_name", "c1_val")
                        .add_env("c2_name", "c2_val")
                        .add_env("name", "new_val")
                        .build()
                )
                .add_ignore("c1_ignore")
                .add_ignore("c2_ignore")
                .with_mode(Mode::Copy)
                .build()
        );
    }
}
