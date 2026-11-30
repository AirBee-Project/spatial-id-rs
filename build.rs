fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(docsrs)");
    println!("cargo::rustc-check-cfg=cfg(local_doc_images)");

    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let normalized = dir.replace('\\', "/");
        let base_url = format!("file:///{}", normalized.trim_start_matches('/'));
        println!("cargo::rustc-env=DOC_BASE_URL={base_url}");
    }
}
