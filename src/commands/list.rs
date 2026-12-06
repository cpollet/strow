use crate::cli::List;
use std::fs;

impl List {
    pub fn execute(&self) -> anyhow::Result<()> {
        let source = self.source.resolve_dir()?;

        for entry in fs::read_dir(&source)? {
            match entry {
                Ok(entry) => {
                    println!(
                        "{}",
                        entry
                            .path()
                            .file_name()
                            .expect("the path is a directory")
                            .display()
                    );
                }
                Err(e) => {
                    eprintln!("Error while reading directory: {e}");
                }
            }
        }

        Ok(())
    }
}
