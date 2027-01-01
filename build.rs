fn main() {
    #[cfg(target_os = "windows")]
    {
        // Garante que o windres.exe do MSYS2 seja encontrado quando nao estiver no PATH global
        let msys_bin = r"C:\msys64\ucrt64\bin";
        if std::path::Path::new(msys_bin).exists() {
            let current_path = std::env::var_os("PATH").unwrap_or_default();
            let mut paths = std::env::split_paths(&current_path).collect::<Vec<_>>();
            paths.push(std::path::PathBuf::from(msys_bin));
            if let Ok(joined) = std::env::join_paths(paths) {
                std::env::set_var("PATH", joined);
            }
        }

        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/plumaiso.ico");
        res.set("ProductName", "PlumaISO");
        res.set("FileDescription", "PlumaISO - Editor Executivo de ISO Windows 11");
        res.set("LegalCopyright", "PlumaISO");
        res.set_manifest(
            r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>"#,
        );
        if let Err(e) = res.compile() {
            println!("cargo:warning=Falha ao compilar recurso Windows: {e}");
        }
    }
}
