use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=mrblib");
    let mut files: Vec<_> = fs::read_dir("mrblib")
        .expect("read mrblib")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rb"))
        .collect();
    files.sort();
    let mut source = String::new();
    for file in files {
        source.push_str(&fs::read_to_string(&file).unwrap());
        source.push('\n');
    }
    let binary = unsafe {
        mruby_compiler2_sys::MRubyCompiler2Context::new()
            .compile(&source)
            .expect("compile built-in Ruby methods")
    };
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("mrblib.mrb"),
        binary,
    )
    .unwrap();
}
