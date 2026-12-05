//! Embute o ícone e os metadados no .exe quando o alvo é Windows.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/icon.ico");
    resource.set("ProductName", "chathist");
    resource.set("FileDescription", "chathist");
    resource
        .compile()
        .expect("falha ao embutir o ícone no .exe");
}
