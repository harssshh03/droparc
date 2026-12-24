# Downloads the latest prebuilt droparc-engine.exe from GitHub Actions into desktop-go\bin\.
# Requires GitHub CLI (`gh`) authenticated against your repo. Never compiles Rust locally.
param(
  [string]$Repo = "",
  [string]$OutDir = "$PSScriptRoot\..\bin"
)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$args = @("run", "download", "--name", "droparc-engine-windows-amd64", "--dir", $OutDir)
if ($Repo) { $args += @("--repo", $Repo) }
Write-Host "Downloading droparc-engine-windows-amd64 into $OutDir ..."
& gh @args
Write-Host "Done: $OutDir\droparc-engine.exe"
