use std::env;
use std::fs;
use std::path::PathBuf;

/// Application Manifest kích hoạt giao diện hiện đại Windows Common Controls v6 (`ComCtl32` 6.0)
/// và độ sắc nét chuẩn màn hình 4K `PerMonitorV2` HiDPI trên Windows 10/11.
const APP_MANIFEST_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="Viki.IME.Desktop" version="0.2.0.0" processorArchitecture="*"/>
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
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor, System</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
"#;

/// Nhúng trực tiếp `assets/app.ico` (đa phân giải 16..256px) và Application Manifest (`RT_MANIFEST`)
/// vào PE Resource (`.rsrc`) của `viki.exe` bằng bộ sinh `.res` thuần Rust.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/icon_v.png");
    println!("cargo:rerun-if-changed=assets/icon_e.png");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let ico_path = PathBuf::from("assets/app.ico");
    let ico_bytes = fs::read(&ico_path).ok();

    let Ok(res_bytes) = build_win32_resources(ico_bytes.as_deref(), APP_MANIFEST_XML.as_bytes()) else {
        return;
    };

    let Ok(out_dir) = env::var("OUT_DIR") else {
        return;
    };
    let res_path = PathBuf::from(out_dir).join("viki_app_resources.res");
    if fs::write(&res_path, res_bytes).is_ok() {
        println!("cargo:rustc-link-arg-bins={}", res_path.display());
        // Tránh xung đột với manifest mặc định của MSVC linker khi ta đã nhúng RT_MANIFEST tùy chỉnh
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    }
}

fn write_res_record(out: &mut Vec<u8>, rt_type: u16, res_id: u16, mem_flags: u16, payload: &[u8]) {
    let data_size = payload.len() as u32;
    let header_size: u32 = 32;

    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&header_size.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&rt_type.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&mem_flags.to_le_bytes());
    out.extend_from_slice(&0x0409u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    out.extend_from_slice(payload);

    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn build_win32_resources(ico_opt: Option<&[u8]>, manifest_xml: &[u8]) -> Result<Vec<u8>, &'static str> {
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    const RT_MANIFEST: u16 = 24;

    let mut res = Vec::with_capacity(manifest_xml.len() + ico_opt.map_or(0, <[u8]>::len) + 512);

    // 1. Bản ghi mở đầu rỗng 32-byte chuẩn của định dạng Win32 `.res`
    write_res_record(&mut res, 0, 0, 0, &[]);

    // 2. Nhúng Icon nhóm 1 nếu có `assets/app.ico`
    if let Some(ico) = ico_opt {
        if ico.len() >= 6 {
            let reserved = u16::from_le_bytes([ico[0], ico[1]]);
            let ico_type = u16::from_le_bytes([ico[2], ico[3]]);
            let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
            if reserved == 0 && ico_type == 1 && count > 0 && ico.len() >= 6 + count * 16 {
                let mut grp_dir = Vec::with_capacity(6 + count * 14);
                grp_dir.extend_from_slice(&ico[0..6]);

                for i in 0..count {
                    let entry_offset = 6 + i * 16;
                    let entry = &ico[entry_offset..entry_offset + 16];
                    let img_size =
                        u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
                    let img_offset =
                        u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
                    if img_offset + img_size > ico.len() {
                        return Err("Dữ liệu frame ICO vượt quá kích thước tệp");
                    }
                    let icon_id = (i + 1) as u16;
                    write_res_record(
                        &mut res,
                        RT_ICON,
                        icon_id,
                        0x1030,
                        &ico[img_offset..img_offset + img_size],
                    );
                    grp_dir.extend_from_slice(&entry[0..12]);
                    grp_dir.extend_from_slice(&icon_id.to_le_bytes());
                }
                write_res_record(&mut res, RT_GROUP_ICON, 1, 0x1030, &grp_dir);
            }
        }
    }

    // 3. Nhúng `RT_MANIFEST` (CREATEPROCESS_MANIFEST_RESOURCE_ID = 1)
    write_res_record(&mut res, RT_MANIFEST, 1, 0x0030, manifest_xml);

    Ok(res)
}
