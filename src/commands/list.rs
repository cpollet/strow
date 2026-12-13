use crate::Env;
use crate::cli::List;
use crate::commands::Command;
use crate::config::Config;
use crate::domain::ResolveDir;

impl Command for List {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        let source = self.source.as_ref().resolve_dir(env)?;

        config.metapackages.iter().for_each(|m| {
            println!("{}", m.name);
        });
        for entry in env.fs.read_dir(&source)? {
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
    use crate::domain::Source;
    use crate::env::EnvBuilder;
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use insta::assert_snapshot;

    #[test]
    fn test_success() {
        let root = create_dirs();
        create_file(&root.source, "package/file.conf", "file content").unwrap();

        let source = Source::from(&root.source);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        List {
            source: Some(source),
        }
        .execute(&mut env, &Config::default())
        .unwrap();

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

        let source = Source::from(&root.source);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        let config = ConfigBuilder::default()
            .add_metapackage(
                MetapackageBuilder::new("foo")
                    .add_package("bar")
                    .add_package("baz"),
            )
            .build();

        List {
            source: Some(source),
        }
        .execute(&mut env, &config)
        .unwrap();

        // todo test me
        assert_snapshot!(format!(
            "{:#?}",
            fs.records(root.source.canonicalize().unwrap()),
        ));
    }
}
