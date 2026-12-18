# GOLDKUSTE_DIRECTSTORAGE_DIAGNOSTICS_V1
# Offline diagnostics. No engine-side overhead.
# Missing runtime evidence is never treated as disabled.

[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$Log
)

$ErrorActionPreference = 'Stop'

$values = [ordered]@{
    Workers = $null
    RequestedWorkers = $null
    BurstWorkers = $null
    Priority = $null
    PriorityKey = $null
    PriorityVendor = $null
    YieldCapMs = $null
    YieldKey = $null
    YieldVendor = $null
    InflateCacheMiB = $null
    Decoder = $null
    StoreState = $null
}

$records = [Collections.Generic.List[object]]::new()
$conflicts = [Collections.Generic.HashSet[string]]::new()

function Set-Metric {
    param(
        [string]$Name,
        $Value
    )

    if ($conflicts.Contains($Name)) {
        return
    }

    if (
        $null -ne $values[$Name] -and
        $values[$Name] -ne $Value
    ) {
        $null = $conflicts.Add($Name)
        $values[$Name] = $null
    } else {
        $values[$Name] = $Value
    }
}

foreach ($raw in [IO.File]::ReadLines(
    (Get-Item -LiteralPath $Log).FullName
)) {
    $line = [regex]::Replace(
        $raw,
        '\x1B\[[0-?]*[ -/]*[@-~]',
        ''
    )

    if ($line -notmatch 'dstorage|directstorage|prefetch') {
        continue
    }

    $records.Add($line)

    if ($line.Contains('dstorage: decompression workers')) {
        foreach ($pair in @(
            @{Field='workers'; Name='Workers'}
            @{Field='requested'; Name='RequestedWorkers'}
            @{Field='burst'; Name='BurstWorkers'}
        )) {
            if ($line -match "\b$($pair.Field)\s*=\s*(\d+)\b") {
                Set-Metric $pair.Name ([int]$Matches[1])
            }
        }
    }

    if ($line.Contains('dstorage: worker thread priority')) {
        if ($line -match '\bpriority\s*=\s*(-?\d+)') {
            Set-Metric Priority ([int]$Matches[1])
        }

        if ($line -match '\bkey\s*=\s*"([^"]+)"') {
            Set-Metric PriorityKey $Matches[1]
        }

        if ($line -match '\bvendor\s*=\s*Some\((\d+)\)') {
            Set-Metric PriorityVendor ([int]$Matches[1])
        }
    }

    if ($line.Contains('dstorage: workers yield to the list translators')) {
        if ($line -match '\bms\s*=\s*(\d+)') {
            Set-Metric YieldCapMs ([int]$Matches[1])
        }

        if ($line -match '\bkey\s*=\s*"([^"]+)"') {
            Set-Metric YieldKey $Matches[1]
        }

        if ($line -match '\bvendor\s*=\s*Some\((\d+)\)') {
            Set-Metric YieldVendor ([int]$Matches[1])
        }
    }

    if ($line.Contains('dstorage: decoded zlib working set')) {
        if ($line -match '\bmb\s*=\s*(\d+)') {
            Set-Metric InflateCacheMiB ([long]$Matches[1])
        }
    }

    if ($line -match 'dstorage: zlib streams inflated with (.+?)(?:\s+\(set|$)') {
        Set-Metric Decoder $Matches[1].Trim()
    }

    if ($line.Contains('dstorage store: new (')) {
        Set-Metric StoreState 'NEW'
    }
}

$vendor = 'UNKNOWN'

if (
    $values.PriorityVendor -eq 4098 -and
    $values.YieldVendor -eq 4098 -and
    $values.PriorityKey -eq 'BOGDY_DSTORAGE_PRIORITY' -and
    $values.YieldKey -eq 'BOGDY_DSTORAGE_YIELD_MS'
) {
    $vendor = 'AMD'
} elseif (
    $values.PriorityVendor -eq 4318 -and
    $values.YieldVendor -eq 4318 -and
    $values.PriorityKey -eq 'BOGDY_NV_DSTORAGE_PRIORITY' -and
    $values.YieldKey -eq 'BOGDY_NV_DSTORAGE_YIELD_MS'
) {
    $vendor = 'NVIDIA'
}

$summary = [PSCustomObject]@{
    Workers = $values.Workers
    RequestedWorkers = $values.RequestedWorkers
    BurstWorkers = $values.BurstWorkers
    Priority = $values.Priority
    PriorityKey = $values.PriorityKey
    PriorityVendor = $values.PriorityVendor
    YieldCapMs = $values.YieldCapMs
    YieldKey = $values.YieldKey
    YieldVendor = $values.YieldVendor
    VendorPolicy = $vendor
    InflateCacheMiB = $values.InflateCacheMiB
    Decoder = $values.Decoder
    StoreState = $values.StoreState
    PrefetchEffective = 'UNKNOWN'
    ThroughputMiBs = $null
    CacheHitRate = $null
    ReadLatencyMs = $null
    ActualYieldTimeMs = $null
    RuntimeRecords = $records.Count
    Conflicts = @($conflicts | Sort-Object)
}

[PSCustomObject]@{
    Summary = $summary
    Evidence = @($records.ToArray())
}