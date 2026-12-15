use crate::Env;
use crate::cli::List;
use crate::commands::Command;
use crate::config::Config;

impl Command for List {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        config.metapackages.iter().for_each(|m| {
            println!("{}", m.name);
        });
        for entry in env.fs.read_dir(&env.strow_home)? {
            if env.fs.is_dir(entry.path()) {
                println!(
                    "{}",
                    entry
                        .path()
                        .file_name()
                        .expect("the path is a directory")
                        .display()
                );
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::{create_dirs, create_file};
    use crate::config::{ConfigBuilder, MetapackageBuilder};
    use crate::env;
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use insta::assert_snapshot;

    #[test]
    fn test_success() {
        let root = create_dirs();
        create_file(&root.source, "package/file.conf", "file content").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        List.execute(&mut env, &Config::default()).unwrap();

        // todo test me
        assert_snapshot!(format!(
            "{:#?}",
            fs.records(root.source.canonicalize().unwrap()),
        ));
    }

    #[test]
    fn test_metapackage_success() {
        let root = create_dirs();
        create_file(&root.source, "package/file.conf", "file content").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        let config = ConfigBuilder::default()
            .add_metapackage(
                MetapackageBuilder::new("foo")
                    .add_package("bar")
                    .add_package("baz"),
            )
            .build();

        List.execute(&mut env, &config).unwrap();

        // todo test me
        assert_snapshot!(format!(
            "{:#?}",
            fs.records(root.source.canonicalize().unwrap()),
        ));
    }
}
