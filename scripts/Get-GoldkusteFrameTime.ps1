# GOLDKUSTE_FRAME_TIME_V1
# Offline diagnostics. No engine-side overhead.

[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$Log,

    [ValidateRange(0, 3600)]
    [int]$WarmupSeconds = 10
)

$ErrorActionPreference = 'Stop'

$culture = [Globalization.CultureInfo]::InvariantCulture

$windows = [Collections.Generic.List[object]]::new()
$hitches = [Collections.Generic.List[object]]::new()

$start = $null
$anchor = 'UNKNOWN'

$pattern = 'frame generation shown:\s*([\d.]+) pictures/s \((\d+) generated, (\d+) the title.s, (\d+) late and left out\);.*?median ([\d.]+) ms, 95th percentile ([\d.]+), 99th ([\d.]+), longest ([\d.]+)'

foreach ($raw in [IO.File]::ReadLines(
    (Get-Item -LiteralPath $Log).FullName
)) {
    $line = [regex]::Replace(
        $raw,
        '\x1B\[[0-?]*[ -/]*[@-~]',
        ''
    )

    if ($line -notmatch '^(\S+Z)\s') {
        continue
    }

    $time = [datetimeoffset]::Parse(
        $Matches[1],
        $culture
    )

    if (
        $null -eq $start -and
        $line.Contains('FSR frame generation: context made')
    ) {
        $start = $time
        $anchor = 'FG_CONTEXT'
    }

    $match = [regex]::Match($line, $pattern)

    if ($match.Success) {
        if ($null -eq $start) {
            $start = $time
            $anchor = 'FIRST_FG_WINDOW'
        }

        $elapsed = ($time - $start).TotalSeconds

        $fps = [double]::Parse(
            $match.Groups[1].Value, $culture
        )

        $generated = [long]$match.Groups[2].Value
        $original = [long]$match.Groups[3].Value
        $dropped = [long]$match.Groups[4].Value

        $total = $generated + $original

        $base = if ($total -gt 0) {
            [math]::Round($fps * $original / $total, 2)
        } else {
            $null
        }

        $windows.Add([PSCustomObject]@{
            Timestamp = $time.ToString('o')
            ElapsedSeconds = [math]::Round($elapsed, 3)
            Warm = ($elapsed -ge ($WarmupSeconds + 5))
            PresentedFPS = $fps
            EstimatedOriginalFPS = $base
            Generated = $generated
            Original = $original
            Dropped = $dropped
            MedianMs = [double]::Parse(
                $match.Groups[5].Value, $culture
            )
            P95Ms = [double]::Parse(
                $match.Groups[6].Value, $culture
            )
            P99Ms = [double]::Parse(
                $match.Groups[7].Value, $culture
            )
            LongestMs = [double]::Parse(
                $match.Groups[8].Value, $culture
            )
        })
    }

    if (
        $line.Contains('hitch: frame interval exceeded threshold') -and
        $line -match '\bdt_ms=([\d.]+)'
    ) {
        $ms = [double]::Parse($Matches[1], $culture)

        $hitches.Add([PSCustomObject]@{
            Timestamp = $time.ToString('o')
            DurationMs = $ms
            Warm = (
                $null -ne $start -and
                ($time - $start).TotalSeconds -ge $WarmupSeconds
            )
        })
    }
}

$warm = @($windows | Where-Object Warm)
$warmHitches = @($hitches | Where-Object Warm)

function Get-Mean {
    param($Rows, [string]$Property)

    if (@($Rows).Count -eq 0) {
        return $null
    }

    $value = ($Rows |
        Measure-Object -Property $Property -Average).Average

    if ($null -eq $value) {
        return $null
    }

    [math]::Round($value, 3)
}

$summary = [PSCustomObject]@{
    WarmupAnchor = $anchor
    WarmupSeconds = $WarmupSeconds
    TotalWindows = $windows.Count
    WarmWindows = $warm.Count
    MeanPresentedFPS = Get-Mean $warm 'PresentedFPS'
    MeanEstimatedOriginalFPS = Get-Mean $warm 'EstimatedOriginalFPS'
    MeanWindowMedianMs = Get-Mean $warm 'MedianMs'
    MeanWindowP95Ms = Get-Mean $warm 'P95Ms'
    MeanWindowP99Ms = Get-Mean $warm 'P99Ms'
    WorstWindowMs = if ($warm.Count -gt 0) {
        ($warm | Measure-Object LongestMs -Maximum).Maximum
    } else {
        $null
    }
    GeneratedFrames = ($warm |
        Measure-Object Generated -Sum).Sum
    OriginalFrames = ($warm |
        Measure-Object Original -Sum).Sum
    DroppedFrames = ($warm |
        Measure-Object Dropped -Sum).Sum
    TotalLoggedHitches = $hitches.Count
    WarmLoggedHitches = $warmHitches.Count
    LoggedHitchesOver50ms = @(
        $warmHitches | Where-Object DurationMs -gt 50
    ).Count
    LoggedHitchesOver100ms = @(
        $warmHitches | Where-Object DurationMs -gt 100
    ).Count
    LoggedHitchesOver200ms = @(
        $warmHitches | Where-Object DurationMs -gt 200
    ).Count
}

[PSCustomObject]@{
    Summary = $summary
    Windows = @($windows.ToArray())
    Hitches = @($hitches.ToArray())
}