use crate::Env;
use crate::cli::List;
use crate::commands::Command;
use crate::config::Config;
use crate::filesystem::Object;

impl Command for List {
    fn execute(self, env: &mut Env, _config: &Config) -> anyhow::Result<()> {
        let mut paths = env
            .fs
            .read_dir(&env.strow_home)?
            .into_iter()
            .map(Object::into_path_buf)
            .collect::<Vec<_>>();
        paths.sort();

        for path in &paths {
            if env.fs.is_dir(path) || env.fs.is_file(path) {
                println!(
                    "{}",
                    path.file_name().expect("the path is a directory").display()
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
}
