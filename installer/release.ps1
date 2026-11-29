#Requires -Version 7
# Makes a PocketKnives release from origin/master, in two steps (docs/specs/installer.md#releases):
#   .\installer\release.ps1             # builds dist\release\v<version>\ from a clean checkout
#   .\installer\release.ps1 -Publish    # tags that commit, pushes the tag, uploads a draft release
# The version is the suite's, [workspace.package] in master's root Cargo.toml; the tag is v<version>.
# Publishing needs the GitHub CLI, signed in (gh auth login).
param([switch]$Publish)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot

function Invoke-Git {
    $out = & git -C $root @args
    if ($LASTEXITCODE -ne 0) { throw "git $args failed" }
    $out
}
function Get-RepoFile([string]$Path) { (Invoke-Git show "${commit}:$Path") -join "`n" }

Invoke-Git fetch --quiet origin master --tags | Out-Null
$commit = Invoke-Git rev-parse origin/master
if ((Get-RepoFile 'Cargo.toml') -notmatch '(?m)^\[workspace\.package\][^\[]*?^version = "([^"]+)"') {
    throw 'The suite version was not found under [workspace.package] in Cargo.toml'
}
$version = $Matches[1]
$tag = "v$version"
$setup = "PocketKnives-Setup-$version.exe"
$out = Join-Path $root "dist\release\$tag"

& git -C $root rev-parse --quiet --verify "refs/tags/$tag" | Out-Null
if ($LASTEXITCODE -eq 0 -or (Invoke-Git ls-remote --tags origin "refs/tags/$tag")) {
    throw "$tag already exists: bump version under [workspace.package] in Cargo.toml on master first"
}

if ($Publish) {
    $built = Join-Path $out 'commit'
    if (-not (Test-Path $built)) { throw "No build of $tag in ${out}: run .\installer\release.ps1 first" }
    if ((Get-Content $built) -ne $commit) {
        throw "master moved since $tag was built ($(Get-Content $built) -> $commit): run .\installer\release.ps1 again"
    }
    Invoke-Git tag -a $tag $commit -m "PocketKnives $version" | Out-Null
    Invoke-Git push --quiet origin "refs/tags/$tag" | Out-Null
    $url = gh release create $tag (Join-Path $out $setup) --repo benjkr/PocketKnives --verify-tag --draft `
        --title "PocketKnives $version" --notes-file (Join-Path $out 'notes.md')
    if ($LASTEXITCODE -ne 0) { throw "gh release create failed; the tag $tag is pushed, so run -Publish's gh step by hand" }
    "Draft release: $url"
    "Check it, then publish it there or with: gh release edit $tag --repo benjkr/PocketKnives --draft=false"
    return
}

# What must be true before anything public (blades/quicktooth/docs/specs/build-and-install.md).
if ((Get-RepoFile 'README.md') -notmatch 'unsigned') { throw 'README.md must say the installer is unsigned (SmartScreen)' }
if ((Get-RepoFile 'blades/quicktooth/README.md') -notmatch 'Alex Martynov[\s\S]*CC Attribution') {
    throw "QuickTooth's README must credit the AirPods icon artwork (Alex Martynov, CC Attribution)"
}

# A clean checkout of exactly that commit, so nothing uncommitted gets in.
$checkout = Join-Path $env:TEMP "pocketknives-release\$tag"
if (Test-Path $checkout) {
    & git -C $root worktree remove --force $checkout 2>$null
    Remove-Item $checkout -Recurse -Force -ErrorAction SilentlyContinue
}
Invoke-Git worktree prune | Out-Null
Invoke-Git worktree add --quiet --detach $checkout $commit | Out-Null
try {
    & (Join-Path $checkout 'installer\build.ps1')
    if (Test-Path $out) { Remove-Item $out -Recurse -Force }
    New-Item -ItemType Directory $out | Out-Null
    Copy-Item (Join-Path $checkout "dist\$setup") $out
} finally {
    Invoke-Git worktree remove --force $checkout | Out-Null
}
$file = Get-Item (Join-Path $out $setup)
$sha = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()

# Release notes: the blades' versions, the PRs merged since the last release, how to install.
$blades = [ordered]@{
    SnipSnap   = 'blades/snipsnap/Cargo.toml'
    QuickTooth = 'blades/quicktooth/win/Cargo.toml'
    NowPlaying = 'blades/nowplaying/Cargo.toml'
    Pulse      = 'blades/pulse/Cargo.toml'
}
$rows = foreach ($name in $blades.Keys) {
    if ((Get-RepoFile $blades[$name]) -notmatch '(?m)^version = "([^"]+)"') { throw "No version in $($blades[$name])" }
    "| $name | $($Matches[1]) |"
}
$previous = Invoke-Git tag --list 'v*' --sort=-v:refname --merged $commit | Select-Object -First 1
$changes = if ($previous) {
    $merges = Invoke-Git log --first-parent --merges --format='%s%x1f%b%x1e' "$previous..$commit"
    $list = ($merges -join "`n") -split "\x1e" | Where-Object { $_.Trim() } | ForEach-Object {
        $subject, $body = $_.Trim() -split "\x1f", 2
        $pr = if ($subject -match '#(\d+)') { " (#$($Matches[1]))" } else { '' }
        $title = ($body -split "`n" | Where-Object { $_.Trim() } | Select-Object -First 1)
        "- $(if ($title) { $title.Trim() } else { $subject })$pr"
    }
    "## Changes since $previous`n`n$($list -join "`n")"
} else { 'The first release.' }

@"
PocketKnives $version, built from $commit on ``master``.

| Blade | Version |
|---|---|
$($rows -join "`n")

$changes

## Install

Download ``$setup`` and run it: it installs for your account, with no admin prompt, and
updates an earlier install in place. Windows 10 2004+ or Windows 11. The installer is unsigned,
so Windows SmartScreen warns about it: choose **More info**, then **Run anyway**.

SHA-256: ``$sha``
"@ | Set-Content (Join-Path $out 'notes.md')
$commit | Set-Content (Join-Path $out 'commit')

"Built $tag from $commit"
"  $($file.FullName) ($([math]::Round($file.Length / 1MB, 1)) MB)"
"  SHA-256 $sha"
"  Notes: $(Join-Path $out 'notes.md')"
"Check them, then: .\installer\release.ps1 -Publish"
