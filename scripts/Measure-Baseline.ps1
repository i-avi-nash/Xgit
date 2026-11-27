#Requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Fixture,
    [Parameter(Mandatory)][string]$Output,
    [ValidateRange(20, 10000)][int]$Iterations = 20,
    [ValidateRange(1, 100)][int]$Warmup = 3
)
. "$PSScriptRoot/GitHarness.ps1"
if (Test-Path -LiteralPath $Output) { throw 'Output must not exist.' }
$manifestPath = Join-Path $Fixture 'manifest.json'
$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
if ($manifest.fixtureVersion -ne 2) { throw 'This harness requires fixture revision 2; generate a new fixture.' }
$repo = [IO.Path]::GetFullPath((Join-Path $Fixture 'repo'))
if ((Invoke-FixtureGit $repo @('rev-parse', 'HEAD')) -ne $manifest.head) { throw 'Fixture HEAD changed.' }
$outputPath = [IO.Path]::GetFullPath($Output)
[void][IO.Directory]::CreateDirectory($outputPath)
$revision = (& $script:GitExecutable -C "$PSScriptRoot/.." rev-parse HEAD).Trim()
$worktreeDirty = [bool](& $script:GitExecutable -C "$PSScriptRoot/.." status --porcelain)
$metadata = [ordered]@{
    revision = $revision; sourceDirty = $worktreeDirty
    timestampUtc = [DateTime]::UtcNow.ToString('o')
    git = (& $script:GitExecutable --version); gitExecutable = $script:GitExecutable
    powershell = $PSVersionTable.PSVersion.ToString()
    os = [Environment]::OSVersion.VersionString
    cpu = (Get-CimInstance Win32_Processor).Name
    ramBytes = (Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory
    gpu = @((Get-CimInstance Win32_VideoController).Name)
    fixture = $manifest; iterations = $Iterations; warmup = $Warmup
    scope = 'Git CLI elapsed wall time including process creation and output capture; no Rust/UI measurement'
    cachePolicy = 'Each sample starts a new Git process. OS cache is uncontrolled. First observation is not cold OS cache. Warm-cache samples follow warmup.'
}
$metadata | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $outputPath 'environment.json') -Encoding utf8
$commands = [ordered]@{
    startup = @('--version')
    status = @('status', '--porcelain=v2', '-z', '--untracked-files=all')
    history = @('log', '-1000', '--format=%H%x00%P%x00%s', '--no-decorate')
    diff = @('diff', '--no-ext-diff', '--no-textconv', '--no-color', '--', (Get-FixturePath 0))
}
$rawPath = Join-Path $outputPath 'samples.jsonl'
$samples = [Collections.Generic.List[object]]::new()
$failed = $false
foreach ($entry in $commands.GetEnumerator()) {
    for ($i = -$Warmup - 1; $i -lt $Iterations; $i++) {
        $kind = if ($i -eq (-$Warmup - 1)) { 'first-observation' } elseif ($i -lt 0) { 'warmup' } else { 'warm-cache' }
        $watch = [Diagnostics.Stopwatch]::StartNew()
        $errorText = $null
        try { [void](Invoke-FixtureGit $repo $entry.Value) } catch { $errorText = $_.Exception.Message; $failed = $true }
        $watch.Stop()
        $sample = [pscustomobject]@{ operation = $entry.Key; kind = $kind; iteration = $i; elapsedMs = $watch.Elapsed.TotalMilliseconds; success = ($null -eq $errorText); error = $errorText }
        $samples.Add($sample)
        $sample | ConvertTo-Json -Compress | Add-Content -LiteralPath $rawPath -Encoding utf8
    }
}
$summary = foreach ($name in $commands.Keys) {
    $measured = @($samples | Where-Object { $_.operation -eq $name -and $_.kind -eq 'warm-cache' })
    $times = @($measured.elapsedMs | Sort-Object)
    $failures = @($measured | Where-Object { -not $_.success }).Count
    [pscustomobject]@{
        operation = $name; samples = $measured.Count; failures = $failures
        p50Ms = if ($failures -eq 0) { $times[[int][Math]::Ceiling(0.50 * $times.Count) - 1] } else { $null }
        p95Ms = if ($failures -eq 0) { $times[[int][Math]::Ceiling(0.95 * $times.Count) - 1] } else { $null }
    }
}
$summary | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $outputPath 'summary.json') -Encoding utf8
$summary | Format-Table
if ($failed) { throw "Benchmark failures retained in $rawPath" }
