mod install;
mod list;
mod uninstall;

#[cfg(test)]
pub mod tests {
    use std::path::PathBuf;
    use std::{fs, io};
    use tempfile::TempDir;

    pub fn create_file(base: &TempDir, path: &str, contents: &str) -> Result<PathBuf, io::Error> {
        let mut file = base.path().to_owned();
        for part in path.split('/') {
            file = file.join(part);
        }

        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(&file, contents)?;
        file.canonicalize()
    }
}
