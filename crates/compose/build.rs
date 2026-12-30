use std::path::{Path, PathBuf};
use windows::core::s;

#[path = "src/live/shader.rs"]
mod shader;

fn main() {
    println!("cargo:rerun-if-changed=src/live");
    println!("cargo:rerun-if-changed=build.rs");
    let to = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let blank = shader::text("float3 scene(float2 p, float2 uv) { return 0; }");
    std::fs::write(to.join("full"), shader::compile(&blank, s!("full"), s!("vs_5_0")).unwrap()).unwrap();
    std::thread::scope(|all| {
        for file in std::fs::read_dir("src/live").unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "hlsl")) {
            let key = file.file_stem().unwrap().to_string_lossy().into_owned();
            if key != "common" && key != "main" {
                let to = &to;
                all.spawn(move || bake(&file, &key, to));
            }
        }
    });
}

fn bake(file: &Path, key: &str, to: &Path) {
    let all = shader::text(&std::fs::read_to_string(file).unwrap());
    let made = |entry| shader::compile(&all, entry, s!("ps_5_0")).unwrap_or_else(|e| panic!("{key}: {e}"));
    std::fs::write(to.join(format!("{key}.pixel")), made(s!("pixel"))).unwrap();
    std::fs::write(to.join(format!("{key}.flow")), if all.starts_with(shader::FLOW) { made(s!("flowing")) } else { vec![] }).unwrap();
}
