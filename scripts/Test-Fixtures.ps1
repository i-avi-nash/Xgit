#Requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Destination,
    [ValidateSet('smoke', 'small', 'medium', 'stress')][string]$Size = 'smoke',
    [switch]$VerifyOnly
)
. "$PSScriptRoot/GitHarness.ps1"
if (-not ('Xgit.TestSupport.FixtureFileVerifier' -as [type])) {
    Add-Type -Path "$PSScriptRoot/FixtureFileVerifier.cs"
}
if (-not $VerifyOnly -and (Test-Path -LiteralPath $Destination)) { throw 'Test destination must not exist.' }
$pair = @('a', 'b') | ForEach-Object { [IO.Path]::GetFullPath((Join-Path $Destination $_)) }
if (-not $VerifyOnly) {
    foreach ($root in $pair) { [void](& "$PSScriptRoot/New-Fixture.ps1" -Destination $root -Size $Size) }
}
$manifests = $pair | ForEach-Object { Get-Content -LiteralPath (Join-Path $_ 'manifest.json') -Raw }
if ($manifests[0] -cne $manifests[1]) { throw 'Determinism failure: manifests differ.' }
$manifest = $manifests[0] | ConvertFrom-Json
if ($manifest.fixtureVersion -ne 2 -or $manifest.size -ne $Size) { throw 'Fixture version/profile mismatch.' }
foreach ($root in $pair) {
    $repo = Join-Path $root 'repo'
    Write-Host "Verifying $repo"
    if ((Invoke-FixtureGit $repo @('rev-parse', 'HEAD')) -cne $manifest.head -or
        (Invoke-FixtureGit $repo @('rev-parse', 'HEAD^{tree}')) -cne $manifest.tree) { throw 'Manifest does not match repository objects.' }
    $paths = (Invoke-FixtureGit $repo @('ls-files')).Split("`n")
    if ($paths.Count -ne $manifest.trackedFiles) { throw 'Tracked file count mismatch.' }
    if ([int](Invoke-FixtureGit $repo @('rev-list', '--count', 'HEAD')) -ne $manifest.commits) { throw 'Commit count mismatch.' }
    $status = (Invoke-FixtureGit $repo @('status', '--porcelain=v1', '--untracked-files=all')).Split("`n")
    if ($status.Count -ne $manifest.dirtyFiles) { throw 'Dirty file count mismatch.' }
    for ($i = 0; $i -lt $manifest.dirtyFiles; $i++) {
        if ($status[$i] -cne (' M ' + (Get-FixturePath $i))) { throw 'Unexpected index/worktree state.' }
    }
    Write-Host "Checking exact bytes for $($paths.Count) files"
    [Xgit.TestSupport.FixtureFileVerifier]::Verify($repo, $paths, $manifest.trackedFiles, $manifest.commits, $manifest.dirtyFiles, $manifest.seed)
    Write-Host 'Checking Git object integrity'
    [void](Invoke-FixtureGit $repo @('fsck', '--full'))
}
# Existing paths must be refused before any modification.
$before = Get-Content -LiteralPath (Join-Path $pair[0] 'manifest.json') -Raw
$refused = $false
try { & "$PSScriptRoot/New-Fixture.ps1" -Destination $pair[0] -Size $Size } catch {
    if ($_.Exception.Message -cne "Destination must not exist: $($pair[0])") { throw }
    $refused = $true
}
if (-not $refused -or $before -cne (Get-Content -LiteralPath (Join-Path $pair[0] 'manifest.json') -Raw)) {
    throw 'Existing destination safety check failed.'
}
Write-Output "PASS: $Size fixture pair, object integrity, counts, contents, dirty/index state and destination refusal."
