[CmdletBinding()]
param(
    [string]$MsysRoot = 'C:\msys64',
    [string]$FfmpegDir = $env:FFMPEG_DIR
)
$ErrorActionPreference = 'Stop'

$mingwBin = Join-Path $MsysRoot 'mingw64\bin'
$gcc = Join-Path $mingwBin 'gcc.exe'
$repair = 'En MSYS2 MINGW64: pacman -S mingw-w64-x86_64-gcc mingw-w64-x86_64-crt mingw-w64-x86_64-binutils. Ver docs/WINDOWS.md.'
if (!(Test-Path -LiteralPath $gcc -PathType Leaf)) {
    throw "Falta $gcc. Indica -MsysRoot si MSYS2 esta en otra carpeta. $repair"
}
$dlltool = Join-Path $mingwBin 'dlltool.exe'
$binutilsRepair = 'En MSYS2 MINGW64 (no Git Bash): pacman -S mingw-w64-x86_64-binutils'
if (!(Test-Path -LiteralPath $dlltool -PathType Leaf)) {
    throw "Falta $dlltool. $binutilsRepair"
}
& $dlltool --version | Out-Null
if ($LASTEXITCODE -ne 0) { throw "No se pudo ejecutar $dlltool. $binutilsRepair" }
$machine = & $gcc -dumpmachine
if ($LASTEXITCODE -ne 0 -or $machine -ne 'x86_64-w64-mingw32') {
    throw "Se necesita GCC de MINGW64, no '$machine'. $repair"
}
$imm = & $gcc '-print-file-name=libimm32.a'
if ($LASTEXITCODE -ne 0 -or !$imm -or $imm -eq 'libimm32.a' -or !(Test-Path -LiteralPath $imm -PathType Leaf)) {
    throw "GCC no encuentra libimm32.a (-limm32). $repair"
}

function Assert-FfmpegSdk([string]$root) {
    $bin = Join-Path $root 'bin'
    $missing = @('avcodec-60', 'avformat-60', 'avutil-58', 'swresample-4', 'swscale-7') |
        ForEach-Object { "$_.dll" } | Where-Object { !(Test-Path -LiteralPath (Join-Path $bin $_) -PathType Leaf) }
    if ($missing) {
        throw "Falta FFmpeg 6.1 Win64 shared en ${bin}: $($missing -join ', '). FFMPEG_DIR debe ser la raiz que contiene bin, no bin ni ffmpeg.exe."
    }
}

if (!$FfmpegDir) {
    $package = 'ffmpeg-6.1.1-full_build-shared'
    $cache = Join-Path $env:LOCALAPPDATA 'PandaHB\sdk'
    $FfmpegDir = Join-Path $cache $package
    if (!(Test-Path -LiteralPath $FfmpegDir)) {
        $tmp = Join-Path $cache ([guid]::NewGuid().ToString())
        New-Item -ItemType Directory -Path $tmp -Force | Out-Null
        try {
            $zip = Join-Path $tmp "$package.zip"
            Write-Host "Descargando $package (solo la primera vez)..."
            Invoke-WebRequest -UseBasicParsing "https://github.com/GyanD/codexffmpeg/releases/download/6.1.1/$package.zip" -OutFile $zip
            if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne '50032B867C3CE74D682D2E9321E9D2A4B8BED37A09CBA41B3980015658FFD498') {
                throw 'El SHA-256 de FFmpeg no coincide. No se instala el SDK.'
            }
            Expand-Archive -LiteralPath $zip -DestinationPath $tmp
            $unpacked = Join-Path $tmp $package
            Assert-FfmpegSdk $unpacked
            Move-Item -LiteralPath $unpacked -Destination $FfmpegDir
        } finally {
            Remove-Item -LiteralPath $tmp -Recurse -Force
        }
    }
}
Assert-FfmpegSdk $FfmpegDir
$env:FFMPEG_DIR = (Resolve-Path -LiteralPath $FfmpegDir).Path
$gcc = (Resolve-Path -LiteralPath $gcc).Path
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $gcc
if (!$env:CMAKE_GENERATOR) { $env:CMAKE_GENERATOR = 'Ninja' }
$ffmpegBin = Join-Path $env:FFMPEG_DIR 'bin'
$first = @($ffmpegBin, (Split-Path -Parent $gcc))
$rest = $env:PATH -split ';' | Where-Object { $_ -and $first -notcontains $_ }
$env:PATH = ($first + @($rest)) -join ';'
$resolvedDlltool = (Get-Command dlltool.exe -CommandType Application | Select-Object -First 1).Path
if ($resolvedDlltool -ne (Resolve-Path -LiteralPath $dlltool).Path) {
    throw "PATH selecciona $resolvedDlltool en lugar de $dlltool. Revisa las rutas de FFmpeg y MSYS2."
}
Write-Host "FFmpeg: $ffmpegBin`nLinker: $gcc`ndlltool: $resolvedDlltool`nimm32:  $imm"
