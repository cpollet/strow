use crate::Env;
use crate::cli::{Install, Reinstall, Uninstall};
use crate::commands::Command;
use crate::config::Config;

impl Command for Reinstall {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        Uninstall {
            full: true,
            packages: self.packages.clone(),
        }
        .execute(env, config)?;

        Install {
            dotfiles: self.dotfiles,
            packages: self.packages,
        }
        .execute(env, config)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::cli::Install;
    use crate::commands::tests::{Tree, create_dirs, create_file};
    use crate::env;
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use insta::assert_snapshot;
    use std::fs;

    #[test]
    fn test_reinstall() {
        let root = create_dirs();

        create_file(&root.source, "package/config/package.conf", "file content").unwrap();
        create_file(&root.source, "package/config/kept.conf", "file content").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            dotfiles: false,
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        fs::remove_file(root.source.as_path().join("package/config/package.conf")).unwrap();

        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Reinstall {
            dotfiles: false,
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }
}
