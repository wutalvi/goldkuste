[CmdletBinding()]
param(
    [string]$GameDirectory,
    [switch]$Diagnostics,
    [switch]$PrepareOnly,
    [switch]$AdaptiveWorkers,
    [switch]$DisableAsyncCompute,
    [switch]$DisableSubmitAhead,
    [ValidateSet('A', 'B')]
    [string]$OptimizationProfile = 'B',
    [switch]$OptimizationProfileCheck,
    [ValidateSet('Default', 'Enabled', 'Disabled')]
    [string]$VendorAmdWriterQueues = 'Default',
    [switch]$NvWriterQueues,
    [switch]$NvUploadPrefill,
    [switch]$NvWindowWait,
    [switch]$VendorExperimentsCheck
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# GOLDKUSTE_VENDOR_CONTROLS_V1
# Experimental settings are explicit and process-local.

$amdWriterOverride = switch ($VendorAmdWriterQueues) {
    'Enabled'  { '1' }
    'Disabled' { '0' }
    default    { $null }
}

if ($VendorAmdWriterQueues -eq 'Default') {
    Remove-Item -LiteralPath 'Env:GOLDKUSTE_AMD_WRITER_QUEUES' `
        -ErrorAction SilentlyContinue
} else {
    [Environment]::SetEnvironmentVariable(
        'GOLDKUSTE_AMD_WRITER_QUEUES',
        [string]$amdWriterOverride,
        'Process'
    )
}

$vendorFlags = [ordered]@{
    BOGDY_NV_FEED_QUEUES = [bool]$NvWriterQueues
    BOGDY_NV_UPLOAD_PREFILL = [bool]$NvUploadPrefill
    BOGDY_NV_WINDOW_WAIT = [bool]$NvWindowWait
}

foreach ($flag in $vendorFlags.Keys) {
    $value = if ($vendorFlags[$flag]) { '1' } else { '0' }

    [Environment]::SetEnvironmentVariable(
        $flag,
        $value,
        'Process'
    )
}

# Exit before game discovery, directory creation or migration.
if ($VendorExperimentsCheck) {
    [ordered]@{
        Profile = $OptimizationProfile
        AMDWriterQueues = $VendorAmdWriterQueues
        AMDOverride = if (
            Test-Path -LiteralPath 'Env:GOLDKUSTE_AMD_WRITER_QUEUES'
        ) {
            $env:GOLDKUSTE_AMD_WRITER_QUEUES
        } else {
            $null
        }
        AMDOverridePresent = Test-Path -LiteralPath `
            'Env:GOLDKUSTE_AMD_WRITER_QUEUES'
        NVWriterQueues = $env:BOGDY_NV_FEED_QUEUES
        NVUploadPrefill = $env:BOGDY_NV_UPLOAD_PREFILL
        NVWindowWait = $env:BOGDY_NV_WINDOW_WAIT
    } | ConvertTo-Json -Compress

    exit 0
}

Write-Host "AMD writer queues policy: $VendorAmdWriterQueues"

foreach ($flag in $vendorFlags.Keys) {
    $value = [Environment]::GetEnvironmentVariable(
        $flag,
        'Process'
    )

    Write-Host "Requested $flag=$value"
}

# GOLDKUSTE_ALPHA2_OPTIMIZATION_PROFILE_V1
# A: conservative allocation backends.
# B: experimental Alpha 2 allocation backends.
# Process-local only; no persistent Windows changes.

$optimizationValue = if ($OptimizationProfile -eq 'B') {
    '1'
} else {
    '0'
}

$optimizationFlags = @(
    'BOGDY_HEAP_KIND_LOCKS'
    'BOGDY_CARD_CONST_POOL'
    'BOGDY_VRAM_ACCOUNTING_ALIGNED'
)

foreach ($optimizationFlag in $optimizationFlags) {
    [Environment]::SetEnvironmentVariable(
        $optimizationFlag,
        $optimizationValue,
        'Process'
    )
}

Write-Host "Optimization profile: $OptimizationProfile" -ForegroundColor Cyan
Write-Host 'OPT005 Heap Fast Filter: ON'

foreach ($optimizationFlag in $optimizationFlags) {
    $effectiveValue = [Environment]::GetEnvironmentVariable(
        $optimizationFlag,
        'Process'
    )

    Write-Host "$optimizationFlag=$effectiveValue"
}

# Diagnostic mode exits before game discovery or data migration.
if ($OptimizationProfileCheck) {
    [ordered]@{
        Profile = $OptimizationProfile
        OPT005 = $true
        OPT003 = ($optimizationValue -eq '1')
        OPT002 = ($optimizationValue -eq '1')
        OPT006 = ($optimizationValue -eq '1')
        HeapKindLocks = $env:BOGDY_HEAP_KIND_LOCKS
        CardConstantPool = $env:BOGDY_CARD_CONST_POOL
        AlignedVRAMAccounting = $env:BOGDY_VRAM_ACCOUNTING_ALIGNED
    } | ConvertTo-Json -Compress

    exit 0
}


$root = Split-Path -Parent $PSScriptRoot
$home_ = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Goldkuste\2.7.0'

$data = Join-Path $home_ 'data'
$legacyData = $null

foreach ($version in @('2.7.0-Beta23', '2.7.0-Beta1', '2.7.0-Alpha2', '2.6.6', '2.6.5', '2.6.4', '2.6.3', '2.6.2', '2.6.1', '2.6.0')) {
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
    throw 'Cierra el juego antes de iniciar Goldkuste 2.7.0 Stable.'
}

if ([string]::IsNullOrWhiteSpace($GameDirectory) -and (Test-Path -LiteralPath $gameNote -PathType Leaf)) {
    $GameDirectory = (Get-Content -LiteralPath $gameNote -Raw).Trim()
}

# Recover the previously registered game directory.
if ([string]::IsNullOrWhiteSpace($GameDirectory)) {
    foreach ($version in @('2.7.0-Beta23', '2.7.0-Beta1', '2.7.0-Alpha2', '2.6.6', '2.6.5', '2.6.4', '2.6.3', '2.6.2', '2.6.1', '2.6.0')) {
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

        Write-Host '[OK] Existing saves and settings copied to Goldkuste 2.7.0 Stable.' -ForegroundColor Green
    }
    catch {
        throw "Save migration failed. Original saves preserved. $_"
    }
}

New-Item -ItemType Directory -Force $home_, $data, $cache, $logs, $results | Out-Null

Set-Content -LiteralPath $gameNote -Value $GameDirectory -Encoding utf8NoBOM

# Goldkuste 2.7.0 Stable configuration.
$env:VICTORY_NO_AUTO_DEPS = '1'
$env:VICTORY_200_PROFILE = 'B'

if ($Diagnostics) {
    $env:VICTORY_200_DIR = $results
}

# GOLDKUSTE_ADAPTIVE_HARDWARE_V1

function Get-GoldkusteWorkerPolicy {
    param(
        [string]$CpuName,
        [int]$PhysicalCores,
        [int]$LogicalProcessors,
        [bool]$ForceAdaptive
    )

    if ($ForceAdaptive) {
        return 'Adaptive'
    }

    $knownCpu = $CpuName -match '\bRyzen\s+7\s+9700X\b'

    if ($knownCpu -and
        $PhysicalCores -eq 8 -and
        $LogicalProcessors -eq 16) {
        return 'Fixed'
    }

    return 'Adaptive'
}

$workerPolicy = 'Adaptive'

try {
    $processors = @(
        Get-CimInstance Win32_Processor -ErrorAction Stop
    )

    if ($processors.Count -eq 1) {
        $cpu = $processors[0]

        $workerPolicy = Get-GoldkusteWorkerPolicy `
            -CpuName $cpu.Name `
            -PhysicalCores $cpu.NumberOfCores `
            -LogicalProcessors $cpu.NumberOfLogicalProcessors `
            -ForceAdaptive ([bool]$AdaptiveWorkers)

        Write-Host "CPU: $($cpu.Name)"
        Write-Host "Physical cores: $($cpu.NumberOfCores)"
        Write-Host "Logical processors: $($cpu.NumberOfLogicalProcessors)"
    }
}
catch {
    Write-Warning 'CPU detection unavailable; using adaptive workers.'
}

Write-Host "Hardware worker policy: $workerPolicy"
if ($workerPolicy -eq 'Adaptive') {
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
Write-Host 'Goldkuste 2.7.0 Stable | Windows x64' -ForegroundColor Cyan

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