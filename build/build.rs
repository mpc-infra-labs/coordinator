use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let proto_dir = manifest_dir.join("proto");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let descriptor_path = out_dir.join("descriptor.bin");

    std::env::set_var("PROTOC", protoc_bin_vendored::protoc_bin_path().unwrap());
    let protoc_include = protoc_bin_vendored::include_path().unwrap();
    let includes = [proto_dir.as_path(), protoc_include.as_path()];

    let protos: Vec<PathBuf> = collect_protos(&proto_dir);

    tonic_build::configure()
        .build_server(true)
        .build_client(true)
        .file_descriptor_set_path(&descriptor_path)
        .compile_protos(&protos, &includes)
        .unwrap();

    println!("cargo:rerun-if-changed=proto");
}

fn collect_protos(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                out.extend(collect_protos(&path));
            } else if path.extension().is_some_and(|e| e == "proto") {
                out.push(path);
            }
        }
    }
    out
}
