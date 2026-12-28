# Claude Code status line that also feeds Leeway.
#
# Reads the status line JSON on stdin, saves the 5-hour and weekly limits to
# ~/.claude/leeway-usage.json, and prints one short line. Nothing else from
# the input is saved. Works in Windows PowerShell 5.1. Keep this file ASCII.
#
# Several sessions can run at once, and an idle one still holds old numbers.
# Within one window usage only goes up, so for the same reset time the lower
# remaining value is the newer one. A later reset time is a newer window.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

# Reset times this close together are the same window.
$SameWindowSecs = 60
# Longer than any real window. A saved reset beyond this is not trusted.
$MaxAheadSecs = 8 * 24 * 3600

$Utf8 = New-Object System.Text.UTF8Encoding($false)

function ConvertTo-Number($value) {
    if ($null -eq $value -or $value -is [string] -or $value -is [bool]) { return $null }
    try { return [decimal]$value } catch { return $null }
}

# A window needs a number and a reset time that is still ahead.
function New-Window($remaining, $resetsAt, [long]$now) {
    $left = ConvertTo-Number $remaining
    $reset = ConvertTo-Number $resetsAt
    if ($null -eq $left -or $null -eq $reset) { return $null }
    if ($reset -le $now -or $reset -gt ($now + $MaxAheadSecs)) { return $null }
    $left = [Math]::Round([Math]::Max([decimal]0, [Math]::Min([decimal]100, $left)), 2)
    return @{ remainingPct = $left; resetsAt = [long]$reset }
}

function Read-Saved([string]$path, [long]$now) {
    $saved = @{}
    try {
        if (-not [IO.File]::Exists($path)) { return $saved }
        $file = [IO.File]::ReadAllText($path, $Utf8) | ConvertFrom-Json
        foreach ($entry in @($file.windows)) {
            if ($null -eq $entry -or @('5h', 'Weekly') -notcontains $entry.label) { continue }
            $window = New-Window $entry.remainingPct $entry.resetsAt $now
            if ($null -ne $window) { $saved[[string]$entry.label] = $window }
        }
    } catch {
        # A damaged file is replaced by the next good reading.
        $saved = @{}
    }
    return $saved
}

function Select-Newer($saved, $incoming) {
    if ($null -eq $saved) { return $incoming }
    if ($null -eq $incoming) { return $saved }
    $gap = $incoming.resetsAt - $saved.resetsAt
    if ($gap -gt $SameWindowSecs) { return $incoming }
    if ($gap -lt -$SameWindowSecs) { return $saved }
    if ($incoming.remainingPct -le $saved.remainingPct) { return $incoming }
    return $saved
}

# The caller holds the mutex, so one fixed temp name is enough and a cancelled
# run cannot leave a pile of them behind.
function Save-Windows([string]$path, $windows) {
    $list = @()
    foreach ($label in '5h', 'Weekly') {
        if ($windows.ContainsKey($label)) {
            $list += [pscustomobject][ordered]@{
                label        = $label
                remainingPct = $windows[$label].remainingPct
                resetsAt     = $windows[$label].resetsAt
            }
        }
    }
    $json = ConvertTo-Json -InputObject ([pscustomobject]@{ windows = $list }) -Depth 4 -Compress
    if ([IO.File]::Exists($path) -and [IO.File]::ReadAllText($path, $Utf8) -eq $json) { return }

    $temp = "$path.tmp"
    [IO.File]::WriteAllText($temp, $json, $Utf8)
    for ($try = 1; $try -le 4; $try++) {
        try {
            if ([IO.File]::Exists($path)) {
                [IO.File]::Replace($temp, $path, [NullString]::Value)
            } else {
                [IO.File]::Move($temp, $path)
            }
            return
        } catch {
            if ($try -eq 4) { throw }
            Start-Sleep -Milliseconds 40
        }
    }
}

function Format-Line($windows) {
    $parts = @()
    foreach ($pair in @(@('5h', '5h'), @('Weekly', 'week'))) {
        if ($windows.ContainsKey($pair[0])) {
            $pct = [int][Math]::Round($windows[$pair[0]].remainingPct, [MidpointRounding]::AwayFromZero)
            $parts += "$($pair[1]) $pct% left"
        }
    }
    if ($parts.Count -eq 0) { return 'no usage data yet' }
    return $parts -join ', '
}

$line = 'no usage data yet'
try {
    $reader = New-Object IO.StreamReader([Console]::OpenStandardInput(), $Utf8)
    $limits = ($reader.ReadToEnd() | ConvertFrom-Json).rate_limits
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()

    $incoming = @{}
    foreach ($pair in @(@('five_hour', '5h'), @('seven_day', 'Weekly'))) {
        if ($null -eq $limits) { break }
        $source = $limits.($pair[0])
        if ($null -eq $source) { continue }
        $used = ConvertTo-Number $source.used_percentage
        if ($null -eq $used) { continue }
        $window = New-Window (100 - $used) $source.resets_at $now
        if ($null -ne $window) { $incoming[$pair[1]] = $window }
    }

    if ($incoming.Count -gt 0) {
        $line = Format-Line $incoming
        $path = [IO.Path]::Combine($env:USERPROFILE, '.claude', 'leeway-usage.json')
        $mutex = New-Object Threading.Mutex($false, 'Local\LeewayClaudeUsage')
        $held = $false
        try {
            try { $held = $mutex.WaitOne(1500) } catch [Threading.AbandonedMutexException] { $held = $true }
            if ($held) {
                $saved = Read-Saved $path $now
                $merged = @{}
                foreach ($label in '5h', 'Weekly') {
                    $window = Select-Newer $saved[$label] $incoming[$label]
                    if ($null -ne $window) { $merged[$label] = $window }
                }
                $line = Format-Line $merged
                Save-Windows $path $merged
            }
        } finally {
            if ($held) { $mutex.ReleaseMutex() }
            $mutex.Dispose()
        }
    }
} catch {
    # A status line must not fail. Keep whatever line we have.
}
[Console]::Out.WriteLine($line)
exit 0
