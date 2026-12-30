#![warn(clippy::unwrap_used, clippy::expect_used, clippy::clone_on_ref_ptr)]
fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/brand/biser-ok.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/brand/biser-ok.ico")
            .set("ProductName", "Бісер ОК")
            .set("FileDescription", "Бісер ОК")
            .compile()?;
    }
    Ok(())
}
