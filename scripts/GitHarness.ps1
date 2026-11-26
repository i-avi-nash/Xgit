# Shared only by disposable-fixture tooling, never production repository operations.
#Requires -Version 7.4
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$script:GitExecutable = (Get-Command git -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source

function New-FixtureGitProcess {
    param([string]$Repository, [string[]]$Arguments)
    $info = [Diagnostics.ProcessStartInfo]::new($script:GitExecutable)
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.RedirectStandardInput = $true
    # Make fixtures independent of the developer's config, templates, helpers and Git env.
    foreach ($key in @($info.Environment.Keys)) {
        if ($key -like 'GIT_*') { [void]$info.Environment.Remove($key) }
    }
    $info.Environment['GIT_CONFIG_NOSYSTEM'] = '1'
    $info.Environment['GIT_CONFIG_GLOBAL'] = 'NUL'
    $info.Environment['GIT_TERMINAL_PROMPT'] = '0'
    $info.Environment['LC_ALL'] = 'C'
    foreach ($arg in @('-C', $Repository, '-c', 'core.autocrlf=false', '-c', 'core.hooksPath=NUL', '-c', 'gc.auto=0') + $Arguments) {
        $info.ArgumentList.Add($arg)
    }
    $process = [Diagnostics.Process]::new()
    $process.StartInfo = $info
    [void]$process.Start()
    return $process
}

function Invoke-FixtureGit {
    param([string]$Repository, [string[]]$Arguments)
    $process = New-FixtureGitProcess $Repository $Arguments
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $process.StandardInput.Close()
        $process.WaitForExit()
        $output = $stdout.GetAwaiter().GetResult()
        $errorText = $stderr.GetAwaiter().GetResult()
        if ($process.ExitCode -ne 0) { throw "Git exited $($process.ExitCode): $errorText" }
        return $output.TrimEnd("`r", "`n")
    } finally { $process.Dispose() }
}

function Get-FixtureContent {
    param([int]$Index, [int]$Revision, [int]$Seed)
    return ("fixture-v2 seed=$Seed file=$Index revision=$Revision ").PadRight(255, '.') + "`n"
}

function Get-FixturePath {
    param([int]$Index)
    # At most 100 entries per tree, instead of rewriting a 100,000-entry tree per commit.
    return ('files/{0:D2}/{1:D2}/{2:D6}.txt' -f [int][Math]::Floor($Index / 10000), [int]([Math]::Floor($Index / 100) % 100), $Index)
}
