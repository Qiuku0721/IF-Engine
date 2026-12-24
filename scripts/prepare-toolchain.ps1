$ErrorActionPreference = 'Stop'
$workspace = Split-Path $PSScriptRoot -Parent
Push-Location -LiteralPath $workspace
try {
    $sysroot = rustc --print sysroot
    if ($LASTEXITCODE -ne 0) { throw 'rustc sysroot lookup failed' }
    $source = Join-Path $sysroot 'lib\rustlib\x86_64-pc-windows-gnu\bin'
    $destination = Join-Path $workspace '.tools\gnu-bin'
    New-Item -ItemType Directory -Path $destination -Force | Out-Null
    # LLVM ar selects its dlltool driver by executable name. The GNU copy
    # distributed with Rust also needs an external assembler on this machine.
    # A fresh clone has no project-local MinGW runtime. Keep the driver and
    # its DLLs together so rustc can generate Windows import libraries.
    foreach ($dll in 'libwinpthread-1.dll', 'libgcc_s_seh-1.dll') {
        Copy-Item -LiteralPath (Join-Path $source $dll) -Destination $destination -Force
    }
    Copy-Item -LiteralPath (Join-Path $source 'llvm-ar.exe') -Destination (Join-Path $destination 'dlltool.exe') -Force
    Copy-Item -LiteralPath (Join-Path $source 'rust-lld.exe') -Destination (Join-Path $destination 'ld.exe') -Force
    Write-Output 'Project-local LLVM dlltool and linker are ready.'
} finally {
    Pop-Location
}
