fn main() {
    println!("cargo::rerun-if-changed=assets/icon.ico");
    // Another program that contains the island brings its own.
    if cfg!(feature = "standalone") && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon_with_id("assets/icon.ico", "1");
        r.set("ProductName", "Ultra Island");
        r.set("FileDescription", "Ultra Island");
        r.set("CompanyName", "Ultra Labs");
        r.set_manifest(
            r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
<compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility>
</assembly>"#,
        );
        r.compile().expect("resources");
    }
}
