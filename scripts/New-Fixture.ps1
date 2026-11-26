#Requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Destination,
    [ValidateSet('smoke', 'small', 'medium', 'stress')][string]$Size = 'small',
    [ValidateRange(0, 2147483647)][int]$Seed = 42
)
. "$PSScriptRoot/GitHarness.ps1"
$sizes = @{ smoke = @(20, 30, 3); small = @(1000, 1000, 10); medium = @(20000, 100000, 100); stress = @(100000, 1000000, 1000) }
$files, $commits, $dirty = $sizes[$Size]
$destinationPath = [IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) { throw "Destination must not exist: $destinationPath" }
[void][IO.Directory]::CreateDirectory($destinationPath)
$repo = Join-Path $destinationPath 'repo'
[void][IO.Directory]::CreateDirectory($repo)
[void](Invoke-FixtureGit $repo @('init', '--initial-branch=main', '--object-format=sha1', '--template='))
$process = New-FixtureGitProcess $repo @('fast-import', '--date-format=raw', '--quiet')
try {
    $stdout = $process.StandardOutput.ReadToEndAsync()
    $stderr = $process.StandardError.ReadToEndAsync()
    $writer = $process.StandardInput
    $writer.NewLine = "`n"
    $writer.AutoFlush = $false
    for ($revision = 0; $revision -lt $commits; $revision++) {
        $writer.WriteLine('commit refs/heads/main')
        $writer.WriteLine("committer Xgit Fixture <fixture@example.invalid> $(1700000000 + $revision) +0000")
        $message = "fixture-v2 commit $revision"
        $writer.WriteLine("data $($message.Length)")
        $writer.WriteLine($message)
        $start = if ($revision -eq 0) { 0 } else { $revision % $files }
        $end = if ($revision -eq 0) { $files } else { $start + 1 }
        for ($i = $start; $i -lt $end; $i++) {
            $writer.WriteLine(('M 100644 inline ' + (Get-FixturePath $i)))
            $writer.WriteLine('data 256')
            $writer.Write((Get-FixtureContent $i $revision $Seed))
            $writer.WriteLine()
        }
        $writer.WriteLine()
    }
    $writer.WriteLine('done')
    $writer.Close()
    $process.WaitForExit()
    [void]$stdout.GetAwaiter().GetResult()
    $errorText = $stderr.GetAwaiter().GetResult()
    if ($process.ExitCode -ne 0) { throw "fast-import failed: $errorText" }
} finally {
    if (-not $process.HasExited) { $process.Kill($true); $process.WaitForExit() }
    $process.Dispose()
}
[void](Invoke-FixtureGit $repo @('reset', '--hard', 'HEAD'))
for ($i = 0; $i -lt $dirty; $i++) {
    $path = Join-Path $repo (Get-FixturePath $i)
    [IO.File]::WriteAllText($path, (Get-FixtureContent $i $commits $Seed), [Text.UTF8Encoding]::new($false))
}
$manifest = [ordered]@{
    fixtureVersion = 2; size = $Size; seed = $Seed; trackedFiles = $files
    commits = $commits; dirtyFiles = $dirty; bytesPerFile = 256
    history = 'linear; initial tree then one cyclic file edit per commit'
    head = Invoke-FixtureGit $repo @('rev-parse', 'HEAD')
    tree = Invoke-FixtureGit $repo @('rev-parse', 'HEAD^{tree}')
}
$manifest | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $destinationPath 'manifest.json') -Encoding utf8
Write-Output $destinationPath
