# Builds DropArc and wraps it in an MSIX for the Microsoft Store (the Store signs it for you, so no certificate is needed).
# Usage (from apps\desktop):   .\msix\build-msix.ps1            builds the app, then the MSIX
#                              .\msix\build-msix.ps1 -SkipBuild reuses the exe you already built
param([switch]$SkipBuild)
$ErrorActionPreference = "Stop"

$here    = Split-Path -Parent $MyInvocation.MyCommand.Path      # ...\apps\desktop\msix
$desktop = Split-Path -Parent $here                             # ...\apps\desktop
$root    = Split-Path -Parent (Split-Path -Parent $desktop)     # repo root (holds the shared target folder)

$id = Get-Content (Join-Path $here "identity.json") -Raw | ConvertFrom-Json
foreach ($k in "name", "publisher", "publisherDisplayName") {
    if (-not $id.$k -or $id.$k -like "PASTE*") { throw "Fill in '$k' in msix\identity.json first (copy it from Partner Center > your MSIX product > Product identity)." }
}

$conf = Get-Content (Join-Path $desktop "src-tauri\tauri.conf.json") -Raw | ConvertFrom-Json
$version = "$($conf.version).0"   # the Store needs four numbers: the first can't be 0 and the last must be 0
if ($version -notmatch '^[1-9]\d*\.\d+\.\d+\.0$') { throw "Version '$($conf.version)' in tauri.conf.json must look like 1.0.0" }

if (-not $SkipBuild) {
    Push-Location $desktop
    try {
        $env:CARGO_BUILD_JOBS = "1"
        pnpm tauri build --no-bundle
        if ($LASTEXITCODE -ne 0) { throw "App build failed" }
    } finally { Pop-Location }
}

$exe = Join-Path $root "target\release\droparc-desktop.exe"
if (-not (Test-Path $exe)) { throw "Could not find $exe. Build the app first." }

$kits = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
$makeappx = Get-ChildItem $kits -Recurse -Filter makeappx.exe -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName -Descending | Select-Object -First 1
if (-not $makeappx) { throw "makeappx.exe not found. Install the Windows 11 SDK: Visual Studio Installer > Modify > Individual components > 'Windows 11 SDK'." }

$stage = Join-Path $here "staging"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Path $stage | Out-Null
Copy-Item $exe (Join-Path $stage "droparc-desktop.exe")
Copy-Item (Join-Path $here "Assets") (Join-Path $stage "Assets") -Recurse

$esc = { param($s) [System.Security.SecurityElement]::Escape($s) }
$xml = Get-Content (Join-Path $here "AppxManifest.xml.template") -Raw
$xml = $xml.Replace("{{NAME}}", (& $esc $id.name)).Replace("{{PUBLISHER}}", (& $esc $id.publisher)).Replace("{{PUBLISHER_DISPLAY}}", (& $esc $id.publisherDisplayName)).Replace("{{VERSION}}", $version)
[System.IO.File]::WriteAllText((Join-Path $stage "AppxManifest.xml"), $xml, (New-Object System.Text.UTF8Encoding $false))

# Lists the icon sizes in Assets, so Windows picks the sharp one for each screen
$makepri = Join-Path $makeappx.DirectoryName "makepri.exe"
$pri = Join-Path $here "staging-pri.xml"
& $makepri createconfig /cf $pri /dq en-US /o | Out-Null
# One package holds every size. The default would split them into side files that are never read.
(Get-Content $pri -Raw) -replace '(?s)<packaging>.*?</packaging>', '' | Set-Content $pri -Encoding UTF8
& $makepri new /pr $stage /cf $pri /of (Join-Path $stage "resources.pri") /mn (Join-Path $stage "AppxManifest.xml") /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw "makepri failed" }
Remove-Item $pri

$out = Join-Path $here ("DropArc_{0}_x64.msix" -f $version)
if (Test-Path $out) { Remove-Item $out }
& $makeappx.FullName pack /d $stage /p $out /o
if ($LASTEXITCODE -ne 0) { throw "makeappx failed" }

Write-Host ""
Write-Host "Done: $out" -ForegroundColor Green
Write-Host "Upload that file to Partner Center (Packages). The Store signs it, so don't sign it yourself."
