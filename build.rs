// Embeds the app icon and version info into the Windows executable.
fn main() {
    println!("cargo:rerun-if-changed=packaging/icons/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("packaging/icons/app.ico")
            .set("ProductName", "RunicDevs Open POS")
            .set("FileDescription", "RunicDevs Open POS")
            .set("CompanyName", "RunicDevs")
            .set("LegalCopyright", "© RunicDevs. MIT licensed.");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed Windows icon: {e}");
        }
    }
}
