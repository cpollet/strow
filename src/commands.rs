use crate::Env;
use crate::config::Config;

mod check;
mod collect;
mod install;
mod list;
mod reinstall;
mod uninstall;

pub trait Command {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()>;
}

#[cfg(test)]
pub mod tests {
    macro_rules! assert_result {
        ($path:expr, $fs:expr) => {
            assert_snapshot!(format!(
                "{}\n{:#?}",
                Tree::new($path.path()).walk($path.path()),
                $fs.records($path.path().canonicalize().unwrap()),
            ));
        };
    }

    pub(crate) use assert_result;
}
