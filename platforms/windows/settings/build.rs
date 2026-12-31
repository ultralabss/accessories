use std::{env, path::PathBuf};

/// Tauri's own manifest, plus Windows 10 and 11 as supported, which the island needs.
const MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
<compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility>
</assembly>"#;

fn main() {
    println!("cargo::rerun-if-changed=icons/icon.ico");
    // The island loads its icon by the number 1.
    let icon = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("icons/icon.ico").display().to_string().replace('\\', "/");
    let windows = tauri_build::WindowsAttributes::new().append_rc_content(format!("1 ICON \"{icon}\"\n")).app_manifest(MANIFEST);
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("resources");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        // tauri-build has just put the DLL next to the program.
        let out = PathBuf::from(env::var("OUT_DIR").unwrap());
        let dll = out.ancestors().map(|d| d.join("WebView2Loader.dll")).find(|p| p.is_file()).expect("WebView2Loader.dll");
        println!("cargo::rustc-env=WEBVIEW2_LOADER={}", dll.display());
    }
}
