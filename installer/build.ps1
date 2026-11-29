# Builds dist\PocketKnives-Setup-<version>.exe: the runner and blades from this checkout, in one
# per-user installer (Inno Setup 6.7+).
#   winget install JRSoftware.InnoSetup     # once, for ISCC.exe
#   .\installer\build.ps1
# Needs Visual Studio (or Build Tools) with "Desktop development with C++" (its libraries and the resource
# compiler) and Rust through rustup (rust-toolchain.toml picks the version). The first build
# downloads the Windows App SDK runtime from nuget.org (runner/winui/stage.ps1; pinned, hash-checked).
# Nothing running is stopped and nothing is written to the blades' folders.
$ErrorActionPreference = 'Stop'
$root  = Split-Path $PSScriptRoot
$stage = Join-Path $PSScriptRoot 'obj\app'

$iscc = @(
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
    Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'
    Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'
    Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe'
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw 'ISCC.exe not found. Install Inno Setup: winget install JRSoftware.InnoSetup' }

if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory $stage | Out-Null

# SnipSnap: its own build.bat, into the stage.
& cmd /c (Join-Path $root 'blades\snipsnap\build.bat') $stage
if ($LASTEXITCODE -ne 0) { throw 'SnipSnap build failed' }

# QuickTooth, NowPlaying, Pulse, the runner (pk.exe) and its Windows 11 settings app: Rust, built from
# the repo root in one Cargo invocation so they share one dependency pass and compile in parallel.
$cargoOut = Join-Path $PSScriptRoot 'obj\cargo'
$release = Join-Path $cargoOut 'release'
Push-Location $root
try {
    cargo build --release -p quicktooth -p nowplaying -p pulse -p pocketknives-runner -p pocketknives-settings --target-dir $cargoOut
    if ($LASTEXITCODE -ne 0) { throw 'Rust workspace build failed' }
} finally { Pop-Location }
Copy-Item (Join-Path $release 'QuickTooth.exe'), (Join-Path $release 'NowPlaying.exe'), (Join-Path $release 'Pulse.exe'), (Join-Path $release 'pk.exe') $stage

# The blade icons the settings windows show, and the pictures of the blades' picture settings
# (icons\<blade>\<key>.<value>.ico), drawn by the blade itself.
$icons = New-Item -ItemType Directory (Join-Path $stage 'icons')
Copy-Item (Join-Path $root 'blades\snipsnap\assets\snipsnap.ico'), (Join-Path $root 'blades\quicktooth\assets\quicktooth.ico'), (Join-Path $root 'blades\nowplaying\assets\nowplaying.ico'), (Join-Path $root 'blades\pulse\assets\pulse.ico') $icons
& (Join-Path $stage 'QuickTooth.exe') --write-setting-pictures (Join-Path $icons 'QuickTooth') | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'QuickTooth could not write its setting pictures' }

# The Windows 11 settings app, with the Windows App SDK runtime beside it.
& (Join-Path $root 'runner\winui\stage.ps1') -Out (Join-Path $stage 'winui') -Exe (Join-Path $release 'pocketknives-settings.exe')

# The suite's version: [workspace.package] in the root Cargo.toml, as the runner has it.
$version = (cargo metadata --no-deps --format-version 1 --manifest-path (Join-Path $root 'Cargo.toml') | ConvertFrom-Json).packages |
    Where-Object name -eq 'pocketknives-runner' | ForEach-Object version
if (-not $version) { throw 'The suite version was not found in Cargo.toml' }
& $iscc /Qp "/DAppSource=$stage" "/DAppVersion=$version" (Join-Path $PSScriptRoot 'PocketKnives.iss')
if ($LASTEXITCODE -ne 0) { throw 'ISCC failed' }

$setup = Get-Item (Join-Path $root "dist\PocketKnives-Setup-$version.exe")
"Built $($setup.FullName) ($([math]::Round($setup.Length / 1MB, 1)) MB)"
