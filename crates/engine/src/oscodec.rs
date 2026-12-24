//! OS-native image codec bridge for HEIC and AVIF (zero GPL/AGPL, zero bundled binaries).
//! - macOS: uses built-in `sips` (Apple ImageIO; supports HEIC read/write and AVIF read natively on macOS 12+).
//! - Windows: uses PowerShell + WinRT `Windows.Graphics.Imaging` (works offline when the user has
//!   Microsoft's HEIF / AV1 Video Extensions installed from the Microsoft Store).
//! - Linux / other: returns a clear error explaining that OS codecs are unavailable.
use std::path::{Path, PathBuf};

use crate::util::Res;

/// True when the OS can likely decode/encode HEIC offline without third-party GPL libraries.
pub fn heic_available() -> bool {
    #[cfg(target_os = "macos")]
    {
        return Path::new("/usr/bin/sips").is_file();
    }
    #[cfg(windows)]
    {
        // Win10/11 can decode HEIC when the HEIF Image Extension is installed.
        return true;
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        false
    }
}

/// True when the OS can likely decode AVIF offline without third-party GPL libraries.
pub fn avif_available() -> bool {
    #[cfg(target_os = "macos")]
    {
        return Path::new("/usr/bin/sips").is_file();
    }
    #[cfg(windows)]
    {
        return true;
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        false
    }
}

/// Transcodes `input` to `target_ext` (`"png"`, `"jpg"`, `"heic"`, `"avif"`, etc.) via OS codecs.
/// Writes to a temporary file and returns the raw bytes (never modifies `input`).
pub fn convert_via_os(input: &Path, target_ext: &str) -> Res<Vec<u8>> {
    let ext = target_ext.to_lowercase();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_out: PathBuf = std::env::temp_dir().join(format!("sling_oscodec_{stamp}.{ext}"));

    #[cfg(target_os = "macos")]
    {
        let sips_fmt = match ext.as_str() {
            "jpg" | "jpeg" => "jpeg",
            "heic" => "heic",
            "png" => "png",
            "tiff" | "tif" => "tiff",
            "bmp" => "bmp",
            "gif" => "gif",
            other => other,
        };
        let status = std::process::Command::new("/usr/bin/sips")
            .arg("-s")
            .arg("format")
            .arg(sips_fmt)
            .arg(input)
            .arg("--out")
            .arg(&tmp_out)
            .status()
            .map_err(|e| format!("Failed to invoke macOS sips: {e}"))?;
        if !status.success() {
            let _ = std::fs::remove_file(&tmp_out);
            return Err(format!("macOS ImageIO/sips could not convert to .{ext}."));
        }
        let bytes = std::fs::read(&tmp_out).map_err(|e| format!("Failed to read codec output: {e}"))?;
        let _ = std::fs::remove_file(&tmp_out);
        return Ok(bytes);
    }

    #[cfg(windows)]
    {
        let in_esc = input.display().to_string().replace('\'', "''");
        let out_esc = tmp_out.display().to_string().replace('\'', "''");
        let encoder_id = match ext.as_str() {
            "jpg" | "jpeg" => "JpegEncoderId",
            "png" => "PngEncoderId",
            "bmp" => "BmpEncoderId",
            "tiff" | "tif" => "TiffEncoderId",
            "gif" => "GifEncoderId",
            "heic" => "HeifEncoderId",
            _ => {
                return Err(format!(
                    "Windows WIC does not have a built-in encoder for .{ext}. Install the codec extension or convert to PNG/JPG."
                ));
            }
        };
        // PowerShell invokes WinRT Windows.Graphics.Imaging directly (offline, zero network).
        let ps = format!(
            "$ErrorActionPreference='Stop';\
             Add-Type -AssemblyName System.Runtime.WindowsRuntime;\
             $asTask=[System.WindowsRuntimeSystemExtensions].GetMethods()|?{{$_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'}}|select -First 1;\
             function Await($op,$t){{$net=$asTask.MakeGenericMethod($t).Invoke($null,@($op));$net.Wait();$net.Result}};\
             [Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]|Out-Null;\
             [Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime]|Out-Null;\
             [Windows.Graphics.Imaging.BitmapEncoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime]|Out-Null;\
             $sf=Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync('{in_esc}')) ([Windows.Storage.StorageFile]);\
             $is=Await ($sf.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream]);\
             $dec=Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($is)) ([Windows.Graphics.Imaging.BitmapDecoder]);\
             $sb=Await ($dec.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap]);\
             $of=[System.IO.File]::Open('{out_esc}',[System.IO.FileMode]::Create);\
             $os=[System.IO.WindowsRuntimeStreamExtensions]::AsRandomAccessStream($of);\
             $enc=Await ([Windows.Graphics.Imaging.BitmapEncoder]::CreateAsync([Windows.Graphics.Imaging.BitmapEncoder]::{encoder_id},$os)) ([Windows.Graphics.Imaging.BitmapEncoder]);\
             $enc.SetSoftwareBitmap($sb);\
             $f=$enc.FlushAsync(); while($f.Status -eq 'Started'){{Start-Sleep -Milliseconds 10}};\
             $of.Close(); $is.Dispose();"
        );
        let status = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &ps])
            .status()
            .map_err(|e| format!("Failed to invoke Windows WIC codec bridge: {e}"))?;
        if !status.success() || !tmp_out.is_file() {
            let _ = std::fs::remove_file(&tmp_out);
            return Err(format!(
                "Windows WIC could not convert this file to .{ext}. For HEIC/AVIF, install Microsoft's HEIF / AV1 Video Extensions."
            ));
        }
        let bytes = std::fs::read(&tmp_out).map_err(|e| format!("Failed to read codec output: {e}"))?;
        let _ = std::fs::remove_file(&tmp_out);
        return Ok(bytes);
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = (input, tmp_out);
        Err(format!("OS codecs for .{ext} are only available on Windows and macOS."))
    }
}
