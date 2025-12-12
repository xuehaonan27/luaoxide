use std::{fs, path::Path};

pub fn read_lua_file<P: AsRef<Path>>(path: P) -> String {
    let file = fs::read_to_string(&path);
    let path = path
        .as_ref()
        .canonicalize()
        .expect(&format!("Path error: {}", path.as_ref().display()));
    let file = file.expect(&format!("Fail to read file {}", path.display()));
    file
}
