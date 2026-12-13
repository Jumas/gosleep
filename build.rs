fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = winres::WindowsResource::new();
    // Cross builds from Linux: mingw-w64 tools carry the target prefix.
    if cfg!(unix) {
        res.set_windres_path("x86_64-w64-mingw32-windres");
        res.set_ar_path("x86_64-w64-mingw32-ar");
    }
    // The tray icon and the dialogs load the icon by this id.
    res.set_icon_with_id("gosleep.ico", "101");
    // TaskDialogIndirect resolves only with Common Controls v6.
    // Per-monitor DPI awareness keeps the lock text sharp and the windows full-size.
    res.set_manifest(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>"#,
    );
    res.set("CompanyName", "Jumas Labs");
    res.set("FileDescription", "gosleep");
    res.set("ProductName", "gosleep");
    res.set("InternalName", "gosleep");
    res.set("OriginalFilename", "gosleep.exe");
    res.set("LegalCopyright", "Copyright (C) Jumas Labs");
    let version = format!("{}.0", env!("CARGO_PKG_VERSION"));
    res.set("FileVersion", &version);
    res.set("ProductVersion", &version);
    res.compile().expect("failed to embed Windows resources");

    // winres links libresource.a, and GNU ld drops its unreferenced object,
    // so the exe would have no icon and no manifest.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR is set by cargo");
        println!("cargo:rustc-link-arg-bins={}/resource.o", out_dir);
    }
}
