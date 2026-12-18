# GOLDKUSTE_VRAM_DIAGNOSTICS_V1
# Offline VRAM diagnostics. No engine-side overhead.
# Engine MB fields represent MiB.

[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$Log
)

$ErrorActionPreference = 'Stop'

$windows = [Collections.Generic.List[object]]::new()
$events = [Collections.Generic.List[object]]::new()

$policies = [ordered]@{
    AdaptiveGuard = 'UNKNOWN'
    AlignedAccounting = 'UNKNOWN'
    AsyncResidency = 'UNKNOWN'
    ResidencyPriority = 'UNKNOWN'
}

$rules = [ordered]@{
    AdaptiveGuard = 'adaptive VRAM guard policy'
    AlignedAccounting = 'cache-line-isolated VRAM accounting'
    AsyncResidency = 'asynchronous residency of new read-only textures'
    ResidencyPriority = 'residency priorities of the card memory'
}

$targetPct = $null
$enterPct = $null
$leavePct = $null
$floorMiB = $null
$physicalMiB = $null
$invalidWindows = 0

foreach ($raw in [IO.File]::ReadLines(
    (Get-Item -LiteralPath $Log).FullName
)) {
    $line = [regex]::Replace(
        $raw,
        '\x1B\[[0-?]*[ -/]*[@-~]',
        ''
    )

    foreach ($key in $rules.Keys) {
        if (
            $line -match $rules[$key] -and
            $line -match '\bon\s*=\s*(true|false)\b'
        ) {
            $state = if ($Matches[1] -eq 'true') {
                'ENABLED'
            } else {
                'DISABLED'
            }

            if ($policies[$key] -eq 'UNKNOWN') {
                $policies[$key] = $state
            } elseif ($policies[$key] -ne $state) {
                $policies[$key] = 'CONFLICT'
            }
        }
    }

    if ($line -match '\bvram_mib=(\d+)') {
        $physicalMiB = [long]$Matches[1]
    }

    if (
        $line.Contains('texture room from the launcher') -and
        $line -match '\bpct=(\d+)'
    ) {
        $targetPct = [int]$Matches[1]
    }

    if ($line.Contains('card memory: VRAM guard (')) {
        if ($line -match '\benter_pct=(\d+)') {
            $enterPct = [int]$Matches[1]
        }

        if ($line -match '\bleave_pct=(\d+)') {
            $leavePct = [int]$Matches[1]
        }

        if ($line -match '\bfloor_mb=(\d+)') {
            $floorMiB = [long]$Matches[1]
        }
    }

    if ($line.Contains('card memory summary')) {
        $fields = @{}

        foreach ($m in [regex]::Matches(
            $line,
            '\b([a-z_]+)=(\d+)\b'
        )) {
            $fields[$m.Groups[1].Value] =
                [long]$m.Groups[2].Value
        }

        $required = @(
            'card_mb',
            'budget_mb',
            'target_mb',
            'budget_samples',
            'over_target_samples',
            'at_budget_samples',
            'min_headroom_mb',
            'window_refused',
            'level'
        )

        $missing = @(
            $required | Where-Object {
                !$fields.ContainsKey($_)
            }
        )

        if (
            $missing.Count -gt 0 -or
            $fields.budget_mb -le 0
        ) {
            $invalidWindows++
            continue
        }

        $windows.Add([PSCustomObject]@{
            Timestamp = ($line -split '\s+')[0]
            UsedMiB = $fields.card_mb
            BudgetMiB = $fields.budget_mb
            TargetMiB = $fields.target_mb
            UsagePct = [math]::Round(
                100.0 * $fields.card_mb /
                $fields.budget_mb, 3
            )
            BudgetSamples = $fields.budget_samples
            OverTargetSamples = $fields.over_target_samples
            AtBudgetSamples = $fields.at_budget_samples
            MinHeadroomMiB = $fields.min_headroom_mb
            WindowRefused = $fields.window_refused
            PressureLevel = $fields.level
        })
    }

    if (
        $line -match 'card memory: VRAM guard #(\d+):'
    ) {
        $events.Add([PSCustomObject]@{
            Type = 'ENTER'
            EventId = [long]$Matches[1]
            Evidence = $line
        })
    } elseif (
        $line -match 'card memory: VRAM guard:.*under.*may grow again'
    ) {
        $events.Add([PSCustomObject]@{
            Type = 'LEAVE'
            EventId = $null
            Evidence = $line
        })
    }
}

function Get-Metric {
    param(
        [string]$Property,
        [ValidateSet('Minimum','Maximum','Sum')]
        [string]$Mode
    )

    if ($windows.Count -eq 0) {
        return $null
    }

    $measurement = $windows |
        Measure-Object -Property $Property `
            -Minimum -Maximum -Sum

    return $measurement.$Mode
}

$summary = [PSCustomObject]@{
    PhysicalVRAMMiB = $physicalMiB
    AdaptiveGuard = $policies.AdaptiveGuard
    AlignedAccounting = $policies.AlignedAccounting
    AsyncResidency = $policies.AsyncResidency
    ResidencyPriority = $policies.ResidencyPriority
    TargetPct = $targetPct
    GuardEnterPct = $enterPct
    GuardLeavePct = $leavePct
    GuardFloorMiB = $floorMiB
    MemoryWindows = $windows.Count
    InvalidWindows = $invalidWindows
    BudgetSamples = Get-Metric BudgetSamples Sum
    OverTargetSamples = Get-Metric OverTargetSamples Sum
    AtBudgetSamples = Get-Metric AtBudgetSamples Sum
    PeakObservedVRAMMiB = Get-Metric UsedMiB Maximum
    PeakObservedUsagePct = Get-Metric UsagePct Maximum
    MinimumBudgetMiB = Get-Metric BudgetMiB Minimum
    MaximumBudgetMiB = Get-Metric BudgetMiB Maximum
    MinimumHeadroomMiB = Get-Metric MinHeadroomMiB Minimum
    RefusedRequests = Get-Metric WindowRefused Sum
    MaximumPressureLevel = Get-Metric PressureLevel Maximum
    LoggedGuardEntries = @(
        $events | Where-Object Type -eq 'ENTER'
    ).Count
    LoggedGuardExits = @(
        $events | Where-Object Type -eq 'LEAVE'
    ).Count
}

[PSCustomObject]@{
    Summary = $summary
    Windows = @($windows.ToArray())
    GuardEvents = @($events.ToArray())
}