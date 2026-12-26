# Makes what a release has for Windows, in target\package: the installer,
# the portable zip and their checksums. It publishes nothing.
#
# The installer needs WiX 5, a build tool that does not go into the program:
#   dotnet tool install --global wix --version 5.0.2
# Without it, only the zip is made. -Wix tells where it is, if not on PATH.
# -Out makes it in a new folder, for when the last one is still in use.
param([string]$Wix = 'wix', [string]$Out = '')
$ErrorActionPreference = 'Stop'

$root = (Resolve-Path "$PSScriptRoot\..\..").Path
$cargo = "$env:USERPROFILE\.cargo\bin\cargo.exe"
$manifest = "$root\Cargo.toml"

# Cargo tells its progress where errors go. Windows PowerShell would stop at
# that when the output of this script is kept in a file.
$ErrorActionPreference = 'Continue'
& $cargo build --release --locked --manifest-path $manifest -p boardcraft -p boardcraft-cli
$built = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
if ($built -ne 0) { throw 'The build failed.' }

$metadata = & $cargo metadata --format-version 1 --locked --manifest-path $manifest `
    --filter-platform x86_64-pc-windows-msvc | Out-String | ConvertFrom-Json
$version = ($metadata.packages | Where-Object { $_.name -eq 'boardcraft' }).version
$name = "boardcraft-$version-windows-x64"

if (-not $out) {
    $out = "$root\target\package"
    if (Test-Path $out) { Remove-Item -Recurse -Force $out }
} elseif (Test-Path $out) {
    throw "$out is there already."
}
$folder = "$out\BoardCraft"
New-Item -ItemType Directory -Force $folder | Out-Null
Copy-Item "$root\target\release\boardcraft.exe", "$root\target\release\boardcraft-cli.exe" $folder
Copy-Item "$root\LICENSE-MIT" "$folder\LICENSE-MIT.txt"
Copy-Item "$root\LICENSE-APACHE" "$folder\LICENSE-APACHE.txt"

# The licences of the libraries in the program ask to go along with it.
$tree = & $cargo tree --locked --manifest-path $manifest -p boardcraft -p boardcraft-cli `
    --edges normal --prefix none --format '{p}' --target x86_64-pc-windows-msvc
$used = @{}
foreach ($line in $tree) {
    if ($line -match '^(\S+) v(\S+)') { $used["$($Matches[1]) $($Matches[2])"] = $true }
}
$text = New-Object System.Text.StringBuilder
[void]$text.AppendLine('BoardCraft uses these libraries, each under its own licence.')
foreach ($package in $metadata.packages | Sort-Object name, version) {
    if (-not $used["$($package.name) $($package.version)"] -or -not $package.source) { continue }
    [void]$text.AppendLine("`r`n$('=' * 72)`r`n$($package.name) $($package.version): $($package.license)")
    [void]$text.AppendLine($package.repository)
    $files = Get-ChildItem (Split-Path $package.manifest_path) -File |
        Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE)' }
    if (-not $files) {
        # ArtCraft's libraries share the licences of their repository.
        $files = Get-ChildItem (Split-Path $package.manifest_path | Join-Path -ChildPath '..\..') -File |
            Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE)' -and $package.source -like 'git+*' }
    }
    foreach ($file in $files) {
        [void]$text.AppendLine("`r`n--- $($file.Name)`r`n")
        [void]$text.AppendLine([IO.File]::ReadAllText($file.FullName))
    }
}
foreach ($language in 'en-gb', 'en-us') {
    $notice = [IO.File]::ReadAllText("$root\assets\spelling\$language\LICENCE-SCOWL.txt")
    [void]$text.AppendLine("`r`n$('=' * 72)`r`nSpelling dictionary $language (SCOWL)`r`n`r`n$notice")
}
$notice = [IO.File]::ReadAllText("$root\assets\fonts\LICENSE-Selawik.txt")
[void]$text.AppendLine("`r`n$('=' * 72)`r`nSelawik, the letters of notes where Segoe UI is missing`r`n`r`n$notice")
[IO.File]::WriteAllText("$folder\THIRD-PARTY.txt", $text.ToString())

Compress-Archive -Path $folder -DestinationPath "$out\$name-portable.zip"
$made = @("$name-portable.zip")

if (Get-Command $Wix -ErrorAction SilentlyContinue) {
    & $Wix build "$PSScriptRoot\boardcraft.wxs" -arch x64 -out "$out\$name.msi" -pdbtype none `
        -d "Version=$version" -d "Folder=$folder" -d "Icon=$root\assets\app-icon\boardcraft.ico"
    if ($LASTEXITCODE -ne 0) { throw 'The installer could not be made.' }
    $made += "$name.msi"
} else {
    Write-Warning 'WiX was not found: only the zip was made.'
}

$sums = foreach ($file in $made) {
    $hash = (Get-FileHash "$out\$file" -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $file"
}
[IO.File]::WriteAllText("$out\SHA256SUMS.txt", ($sums -join "`n") + "`n")
Get-ChildItem $out -File | Select-Object Name, Length | Format-Table -AutoSize
