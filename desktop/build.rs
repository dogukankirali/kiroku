//! Windows: exe'ye ikon, sürüm bilgisi ve uygulama bildirimi (manifest) gömülür.
//! Diğer hedeflerde hiçbir şey yapmaz.

fn main() {
    println!("cargo:rerun-if-changed=assets/kiroku.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    // Linux'tan MinGW ile çapraz derleme: araç zincirinin windres'i
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") && cfg!(not(windows)) {
        res.set_toolkit_path("/usr/bin").set_windres_path("x86_64-w64-mingw32-windres").set_ar_path("x86_64-w64-mingw32-ar");
    }
    res.set_icon("assets/kiroku.ico")
        .set("FileDescription", "Kiroku")
        .set("ProductName", "Kiroku")
        .set("InternalName", "kiroku")
        .set("OriginalFilename", "kiroku.exe")
        .set("LegalCopyright", "Kiroku")
        .set_language(0x041f) // Türkçe
        .set_manifest(MANIFEST);
    if let Err(err) = res.compile() {
        // Kaynak derleyicisi yoksa (ör. eksik Windows SDK) exe yine derlensin; yalnızca ikon eksik kalır
        println!("cargo:warning=Windows kaynakları gömülemedi: {err}");
    }
}

/// Yüksek DPI (Per-Monitor v2), Windows 10/11 uyumluluğu, UTF-8 kod sayfası ve
/// dosya pencereleri için Common Controls 6
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="Kiroku.Desktop" version="1.0.0.0"/>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
    </windowsSettings>
  </application>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>
"#;
