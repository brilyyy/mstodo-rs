# Builds dist/mstodo-VERSION-windows-x86_64.zip: mstodo.exe and the license. Needs the WebView2
# runtime on the target (Windows 11 and current Windows 10 have it).
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches.Groups[1].Value
cargo build --release --locked -p mstodo-ui
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
# Check the executable before publishing the ZIP.
$stream = [IO.File]::OpenRead((Resolve-Path 'target/release/mstodo.exe').Path)
try {
    $pe = [System.Reflection.PortableExecutable.PEReader]::new($stream)
    if ($pe.PEHeaders.PEHeader.Subsystem -ne [System.Reflection.PortableExecutable.Subsystem]::WindowsGui) {
        throw 'mstodo.exe must use the Windows GUI subsystem'
    }
} finally {
    if ($pe) { $pe.Dispose() }
    $stream.Dispose()
}

New-Item -ItemType Directory -Force dist | Out-Null
$stage = 'dist/stage-windows'
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory $stage | Out-Null
Copy-Item target/release/mstodo.exe, LICENSE $stage
$out = "dist/mstodo-$version-windows-x86_64.zip"
Remove-Item -Force $out -ErrorAction SilentlyContinue
Compress-Archive -Path "$stage/*" -DestinationPath $out
Remove-Item -Recurse -Force $stage
Write-Output $out
