fn main() {
    println!("cargo:rerun-if-changed=assets/pomar.rc");
    println!("cargo:rerun-if-changed=assets/pomar.ico");
    let _ = embed_resource::compile("assets/pomar.rc", embed_resource::NONE);
}
