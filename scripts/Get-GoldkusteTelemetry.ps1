# GOLDKUSTE_TELEMETRY_ADAPTER_V1
# Read-only structured telemetry adapter.

[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$Log,

    [ValidateSet(
        'RuntimeEvidence',
        'FrameTime',
        'VRAM',
        'DirectStorage'
    )]
    [string]$Mode = 'RuntimeEvidence'
)

$ErrorActionPreference = 'Stop'

$file = Get-Item -LiteralPath $Log

if (
    $file.PSIsContainer -or
    $file.Length -eq 0 -or
    $file.Name -notlike '*-runtime.log'
) {
    throw 'Invalid runtime log'
}

if ($file.Length -gt 64MB) {
    throw 'Runtime log exceeds diagnostic size limit'
}

$length = $file.Length
$modified = $file.LastWriteTimeUtc

$analyzers = @{
    RuntimeEvidence = 'Get-GoldkusteRuntimeEvidence.ps1'
    FrameTime = 'Get-GoldkusteFrameTime.ps1'
    VRAM = 'Get-GoldkusteVRAM.ps1'
    DirectStorage = 'Get-GoldkusteDirectStorage.ps1'
}

$script = Join-Path $PSScriptRoot $analyzers[$Mode]

if (!(Test-Path -LiteralPath $script -PathType Leaf)) {
    throw "Diagnostic analyzer unavailable: $Mode"
}

$data = switch ($Mode) {
    'RuntimeEvidence' {
        @{
            Components = @(& $script -Log $file.FullName)
        }
    }

    'FrameTime' {
        # GOLDKUSTE_FRAME_TIME_SERIES_V1

        $result = & $script -Log $file.FullName

        $windows = @(
            $result.Windows |
                Where-Object { $null -ne $_ }
        )

        $hitches = @(
            $result.Hitches |
                Where-Object { $null -ne $_ }
        )

        $maxWindows = 512
        $maxHitches = 256

        @{
            Summary = $result.Summary

            Windows = @(
                $windows |
                    Select-Object -Last $maxWindows
            )

            Hitches = @(
                $hitches |
                    Select-Object -Last $maxHitches
            )

            SeriesInfo = @{
                TotalWindows = $windows.Count
                TotalHitches = $hitches.Count

                WindowsTruncated = (
                    $windows.Count -gt $maxWindows
                )

                HitchesTruncated = (
                    $hitches.Count -gt $maxHitches
                )

                Selection = 'MostRecent'
            }
        }
    }

    'VRAM' {
        # GOLDKUSTE_VRAM_SERIES_V1

        $result = & $script -Log $file.FullName

        $windows = @(
            $result.Windows |
                Where-Object { $null -ne $_ }
        )

        $events = @(
            $result.GuardEvents |
                Where-Object { $null -ne $_ }
        )

        @{
            Summary = $result.Summary

            Windows = @(
                $windows | Select-Object -Last 512
            )

            GuardEvents = @(
                $events | Select-Object -Last 256
            )

            SeriesInfo = @{
                TotalWindows = $windows.Count
                TotalGuardEvents = $events.Count
                WindowsTruncated = ($windows.Count -gt 512)
                GuardEventsTruncated = ($events.Count -gt 256)
                Selection = 'MostRecent'
            }
        }
    }

    'DirectStorage' {
        # GOLDKUSTE_STORAGE_SERIES_V1

        $result = & $script -Log $file.FullName

        $records = @(
            $result.Evidence |
                Where-Object { $null -ne $_ } |
                ForEach-Object {
                    @{
                        Message = [string]$_
                    }
                }
        )

        @{
            Summary = $result.Summary

            Records = @(
                $records | Select-Object -Last 256
            )

            SeriesInfo = @{
                TotalRecords = $records.Count
                RecordsTruncated = ($records.Count -gt 256)
                Selection = 'MostRecent'
            }
        }
    }
}

$current = Get-Item -LiteralPath $file.FullName

if (
    $current.Length -ne $length -or
    $current.LastWriteTimeUtc -ne $modified
) {
    throw 'Runtime log changed during analysis. Retry after the session.'
}

[PSCustomObject]@{
    SchemaVersion = 1
    Mode = $Mode
    Filename = $file.Name
    SourceBytes = $length
    SourceModifiedUtc = $modified.ToString('o')
    AnalyzedAtUtc = [datetime]::UtcNow.ToString('o')
    Data = $data
} | ConvertTo-Json -Depth 10 -Compress