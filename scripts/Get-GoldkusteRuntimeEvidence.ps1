# GOLDKUSTE_RUNTIME_EVIDENCE_V1
# Read-only runtime evidence collector.
# Missing evidence is UNKNOWN, not disabled.

[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$Log
)

$ErrorActionPreference = 'Stop'

$file = Get-Item -LiteralPath $Log

if ($file.PSIsContainer -or $file.Length -eq 0) {
    throw 'Invalid runtime log'
}

$rules = [ordered]@{
    OPT002 = 'perf: shared card constant pool'
    OPT003 = 'perf: independent heap kind locks'
    ScopedCardCopy = 'copies of list constants on the card: scoped enhanced buffer barriers'
    FeedQueues = 'the fed graphics heap: announcements through shards of their own'
    NvidiaUploadPrefill = 'Goldkuste: NVIDIA upload prefill'
    DirectStoragePriority = 'dstorage: worker thread priority'
    DirectStorageYield = 'dstorage: workers yield to the list translators'
    VRAMGuard = 'card memory: VRAM guard #\d+'
    FrameHitches = 'hitch: frame interval exceeded threshold'
    FrameGeneration = 'frame generation shown:'
}

$counts = @{}
$last = @{}
$states = @{}

foreach ($key in $rules.Keys) {
    $counts[$key] = 0
    $last[$key] = $null
    $states[$key] = 'UNKNOWN'
}

# GOLDKUSTE_RUNTIME_PARSER_V2
foreach ($rawLine in [IO.File]::ReadLines($file.FullName)) {
    $line = [regex]::Replace(
        $rawLine,
        '\x1B\[[0-?]*[ -/]*[@-~]',
        ''
    )
    foreach ($key in $rules.Keys) {
        if ($line -notmatch $rules[$key]) {
            continue
        }

        $counts[$key]++
        $last[$key] = $line

        $field = if ($key -eq 'FeedQueues') {
            'writer_queues'
        } else {
            'on'
        }

        $state = 'REPORTED'

        if ($key -in @(
            'OPT002',
            'OPT003',
            'ScopedCardCopy',
            'FeedQueues',
            'NvidiaUploadPrefill'
        )) {
            if ($line -match "\b${field}\s*=\s*(true|false)\b") {
                $state = if ($Matches[1] -eq 'true') {
                    'ENABLED'
                } else {
                    'DISABLED'
                }
            } else {
                $state = 'UNKNOWN'
            }
        }

        if ($key -in @(
            'VRAMGuard',
            'FrameHitches',
            'FrameGeneration'
        )) {
            $state = 'OBSERVED'
        }

        if ($states[$key] -eq 'CONFLICT') {
            continue
        }

        if (
            $states[$key] -in @('ENABLED', 'DISABLED') -and
            $state -in @('ENABLED', 'DISABLED') -and
            $states[$key] -ne $state
        ) {
            $states[$key] = 'CONFLICT'
        } elseif ($state -ne 'UNKNOWN') {
            $states[$key] = $state
        }
    }
}

foreach ($key in $rules.Keys) {
    [PSCustomObject]@{
        Component = $key
        State = $states[$key]
        LogRecords = $counts[$key]
        Evidence = $last[$key]
    }
}