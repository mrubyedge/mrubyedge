use std::{env, fs, path::PathBuf, process::Command};

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn source_revision() -> Option<String> {
    println!("cargo:rerun-if-env-changed=MRUBY_REVISION");
    if let Ok(revision) = env::var("MRUBY_REVISION") {
        return Some(revision);
    }
    // A crates.io archive has no .git directory. Cargo records its source
    // commit in this file when it builds the archive from a Git checkout.
    if let Ok(info) = fs::read_to_string(".cargo_vcs_info.json") {
        println!("cargo:rerun-if-changed=.cargo_vcs_info.json");
        return info
            .split_once("\"sha1\"")?
            .1
            .split('"')
            .nth(1)
            .map(str::to_owned);
    }
    git(&["ls-files", "--error-unmatch", "Cargo.toml"])?;
    for file in ["HEAD", "packed-refs"] {
        if let Some(path) =
            git(&["rev-parse", "--git-path", file]).filter(|s| std::path::Path::new(s).exists())
        {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"])
        && let Some(path) = git(&["rev-parse", "--git-path", &branch])
    {
        println!("cargo:rerun-if-changed={path}");
    }
    git(&["rev-parse", "--verify", "HEAD"])
}

fn main() {
    let revision = source_revision()
        .filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|s| s.to_ascii_lowercase());
    println!(
        "cargo:rustc-env=MRUBY_REVISION={}",
        revision.as_deref().unwrap_or("HEAD")
    );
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
