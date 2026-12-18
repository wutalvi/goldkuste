[CmdletBinding()]
param(
    [string]$GameDirectory,
    [switch]$Diagnostics,
    [switch]$PrepareOnly,
    [switch]$AdaptiveWorkers,
    [switch]$DisableAsyncCompute,
    [switch]$DisableSubmitAhead
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
$home_ = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Goldkuste\2.7.0-Alpha1'

$data = Join-Path $home_ 'data'
$legacyData = $null

foreach ($version in @('2.6.6', '2.6.5', '2.6.4', '2.6.3', '2.6.2', '2.6.1', '2.6.0')) {
    $candidate = Join-Path `
        ([Environment]::GetFolderPath('LocalApplicationData')) `
        "Goldkuste\$version\data"

    if ((Test-Path -LiteralPath $candidate -PathType Container) -and
        ($null -ne (Get-ChildItem -LiteralPath $candidate -Force |
            Select-Object -First 1))) {

        $legacyData = $candidate
        break
    }
}
$cache = Join-Path $home_ 'bogdy-cache'
$logs = Join-Path $home_ 'logs'
$results = Join-Path $home_ ('resultados\' + (Get-Date -Format yyyyMMdd-HHmmssfff))
$gameNote = Join-Path $home_ 'game-folder.txt'

if (Get-Process victory-amd,game_scarlett_master -ErrorAction SilentlyContinue) {
    throw 'Cierra el juego antes de iniciar Goldkuste 2.7.0 Alpha 1.'
}

if ([string]::IsNullOrWhiteSpace($GameDirectory) -and (Test-Path -LiteralPath $gameNote -PathType Leaf)) {
    $GameDirectory = (Get-Content -LiteralPath $gameNote -Raw).Trim()
}

# Recover the previously registered game directory.
if ([string]::IsNullOrWhiteSpace($GameDirectory)) {
    foreach ($version in @('2.6.6', '2.6.5', '2.6.4', '2.6.3', '2.6.2', '2.6.1', '2.6.0')) {
        $legacyNote = Join-Path `
            ([Environment]::GetFolderPath('LocalApplicationData')) `
            "Goldkuste\$version\game-folder.txt"

        if (Test-Path -LiteralPath $legacyNote -PathType Leaf) {
            $candidateGame = (Get-Content -LiteralPath $legacyNote -Raw).Trim()

            if (![string]::IsNullOrWhiteSpace($candidateGame) -and
                (Test-Path -LiteralPath (Join-Path $candidateGame 'game_scarlett_master.exe') -PathType Leaf)) {

                $GameDirectory = $candidateGame
                Write-Host "[OK] Existing game directory recovered from $version." -ForegroundColor Green
                break
            }
        }
    }
}

if ([string]::IsNullOrWhiteSpace($GameDirectory) -or !(Test-Path -LiteralPath (Join-Path $GameDirectory 'game_scarlett_master.exe') -PathType Leaf)) {
    $GameDirectory = (Read-Host 'Carpeta de tu instalacion local autorizada del juego').Trim().Trim('"')
}

if ([string]::IsNullOrWhiteSpace($GameDirectory)) {
    throw 'No se ha indicado una carpeta.'
}

$GameDirectory = (Get-Item -LiteralPath $GameDirectory).FullName

if (!(Test-Path -LiteralPath (Join-Path $GameDirectory 'game_scarlett_master.exe') -PathType Leaf)) {
    throw 'La carpeta indicada no contiene el ejecutable del juego.'
}

# Reset temporary performance and diagnostic overrides.
$temporarySwitches = @(
    'VICTORY_200_DIR'
    'VICTORY_200_PROFILE'
    'VICTORY_F10_START'
    'VICTORY_LAUNCHER_SWITCHES'
    'BOGDY_FRAME_RATE'
    'BOGDY_PROFILE'
    'BOGDY_LOG'
    'BOGDY_D3D12_DRED'
    'BOGDY_TRACY_WAIT'
    'BOGDY_TRACY_FINE'
)

foreach ($name in $temporarySwitches) {
    [Environment]::SetEnvironmentVariable($name, $null, 'Process')
}

# Migrate existing saves and settings on the first launch.
if (!(Test-Path -LiteralPath $data) -and
    ($null -ne $legacyData) -and
    (Test-Path -LiteralPath $legacyData -PathType Container)) {

    New-Item -ItemType Directory -Force $home_ | Out-Null

    $temporaryData = Join-Path $home_ ('data-migration-' + [guid]::NewGuid().ToString('N'))

    try {
        Copy-Item -LiteralPath $legacyData `
            -Destination $temporaryData -Recurse -Force

        Move-Item -LiteralPath $temporaryData -Destination $data

        Write-Host '[OK] Existing saves and settings copied to Goldkuste 2.7.0 Alpha 1.' -ForegroundColor Green
    }
    catch {
        throw "Save migration failed. Original saves preserved. $_"
    }
}

New-Item -ItemType Directory -Force $home_, $data, $cache, $logs, $results | Out-Null

Set-Content -LiteralPath $gameNote -Value $GameDirectory -Encoding utf8NoBOM

# Goldkuste 2.7.0 Alpha 1 configuration.
$env:VICTORY_NO_AUTO_DEPS = '1'
$env:VICTORY_200_PROFILE = 'B'

if ($Diagnostics) {
    $env:VICTORY_200_DIR = $results
}

# AMD Zen 5 / RDNA 4.
if ($AdaptiveWorkers) {
    Remove-Item Env:BOGDY_THIN_THREADS -ErrorAction SilentlyContinue
    Remove-Item Env:BOGDY_DSTORAGE_WORKERS -ErrorAction SilentlyContinue

    $env:BOGDY_DSTORAGE_ADAPTIVE = '1'

    Write-Host 'Worker profile: Adaptive' -ForegroundColor Cyan
} else {
    $env:BOGDY_DSTORAGE_ADAPTIVE = '0'
    $env:BOGDY_THIN_THREADS = '14'
    $env:BOGDY_DSTORAGE_WORKERS = '12'

    Write-Host 'Worker profile: Fixed' -ForegroundColor Cyan
}
# GOLDKUSTE_RUNTIME_CONTROLS_V1
$env:BOGDY_ASYNC_COMPUTE = if ($DisableAsyncCompute) { '0' } else { '1' }
$env:BOGDY_SUBMIT_AHEAD = if ($DisableSubmitAhead) { '0' } else { '1' }

Write-Host "Async Compute: $env:BOGDY_ASYNC_COMPUTE" -ForegroundColor Cyan
Write-Host "Submit Ahead: $env:BOGDY_SUBMIT_AHEAD" -ForegroundColor Cyan
$env:BOGDY_DSTORAGE_YIELD_MS = '4'
$env:BOGDY_DSTORAGE_PREFETCH_MB = '6144'
$env:BOGDY_FSR_FG_PROXY = '0'
$env:BOGDY_PERF_OVERLAY = '1'
$env:BOGDY_BORDERLESS_STRETCH = '1'

# Unlimited FPS and persistent F10 settings.
Write-Host 'Goldkuste 2.7.0 Alpha 1 | Windows x64' -ForegroundColor Cyan

if ($Diagnostics) {
    Write-Host "F11: $results"
}

if ($PrepareOnly) {
    & (Join-Path $PSScriptRoot 'PREPARE_AMD.ps1') `
        -GameDirectory $GameDirectory `
        -DataDirectory $data `
        -CacheDirectory $cache `
        -LogDirectory $logs

    exit $LASTEXITCODE
}

& (Join-Path $PSScriptRoot 'PLAY_AMD.ps1') `
    -GameDirectory $GameDirectory `
    -DataDirectory $data `
    -CacheDirectory $cache `
    -LogDirectory $logs `
    -Console series-s

exit $LASTEXITCODE