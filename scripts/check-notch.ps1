param([string]$OutputDirectory = '')

$ErrorActionPreference = 'Stop'
$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
Set-Location -LiteralPath $repositoryRoot
if (-not $OutputDirectory) {
    $OutputDirectory = Join-Path $repositoryRoot ('target/notch-checks/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
}
$OutputDirectory = [IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null

function Get-SourceManifest {
    $paths = @(& git ls-files --cached --others --exclude-standard)
    if ($LASTEXITCODE -ne 0) { throw 'Cannot enumerate repository files.' }
    @($paths | Sort-Object -Unique | Where-Object {
        $_ -match '^(src/|ui/|assets/|scripts/|Cargo\.(toml|lock)$|build\.rs$|AGENTS\.md$|\.cargo/)'
    } | ForEach-Object {
        $absolute = Join-Path $repositoryRoot $_
        [ordered]@{
            path = $_
            sha256 = if (Test-Path -LiteralPath $absolute -PathType Leaf) {
                (Get-FileHash -LiteralPath $absolute -Algorithm SHA256).Hash
            } else { 'DELETED' }
        }
    })
}

$result = [ordered]@{
    started_utc = [DateTime]::UtcNow.ToString('o')
    head = (& git rev-parse HEAD)
    worktree = @(& git status --porcelain --untracked-files=all)
    status = 'running'
    checks = @()
    ui_verification = 'pending; requires observed runtime evidence'
    independent_review = 'pending; requires a different reviewer'
}
$exitCode = 1
try {
    $manifest = @(Get-SourceManifest)
    $manifestJson = ConvertTo-Json -InputObject $manifest -Depth 5
    $manifestJson | Set-Content -LiteralPath (Join-Path $OutputDirectory 'source-manifest.json') -Encoding UTF8
    $result.source_manifest_sha256 = (Get-FileHash -LiteralPath (Join-Path $OutputDirectory 'source-manifest.json')).Hash
    $checks = @(
        @{ name = 'format'; command = 'cargo'; arguments = @('fmt', '--check') },
        @{ name = 'clippy'; command = 'cargo'; arguments = @('clippy', '--all-targets', '--', '-D', 'warnings') },
        @{ name = 'tests'; command = 'cargo'; arguments = @('test') },
        @{ name = 'rustdoc'; command = 'cargo'; arguments = @('doc', '--no-deps') },
        @{ name = 'whitespace'; command = 'git'; arguments = @('diff', '--check') }
    )
    foreach ($check in $checks) {
        $log = Join-Path $OutputDirectory ($check.name + '.log')
        $stderrLog = Join-Path $OutputDirectory ($check.name + '.stderr.log')
        $started = [DateTime]::UtcNow
        $nativePreference = $ErrorActionPreference
        $oldRustdocFlags = $env:RUSTDOCFLAGS
        try {
            if ($check.name -eq 'rustdoc') { $env:RUSTDOCFLAGS = "$oldRustdocFlags -D warnings".Trim() }
            $ErrorActionPreference = 'Continue'
            $executable = (Get-Command $check.command -ErrorAction Stop).Source
            $process = Start-Process -FilePath $executable `
                -ArgumentList $check.arguments `
                -Wait -PassThru -WindowStyle Hidden `
                -RedirectStandardOutput $log -RedirectStandardError $stderrLog
            $code = $process.ExitCode
        } finally {
            $ErrorActionPreference = $nativePreference
            $env:RUSTDOCFLAGS = $oldRustdocFlags
        }
        $result.checks += [ordered]@{
            name = $check.name
            command = $check.command + ' ' + ($check.arguments -join ' ')
            exit_code = $code
            duration_seconds = ([DateTime]::UtcNow - $started).TotalSeconds
            log = $log
            stderr_log = $stderrLog
        }
        if ($code -ne 0) { throw "Check failed: $($check.name), exit code $code. See $log" }
    }
    $lineCounts = @(Get-ChildItem -LiteralPath (Join-Path $repositoryRoot 'src'), (Join-Path $repositoryRoot 'ui') -Recurse -File |
        Where-Object Extension -In '.rs', '.slint' | ForEach-Object {
            [ordered]@{ path = $_.FullName; lines = [IO.File]::ReadAllLines($_.FullName).Length }
        })
    $lineCounts += [ordered]@{ path = 'build.rs'; lines = [IO.File]::ReadAllLines((Join-Path $repositoryRoot 'build.rs')).Length }
    ConvertTo-Json -InputObject $lineCounts | Set-Content -LiteralPath (Join-Path $OutputDirectory 'line-counts.json') -Encoding UTF8
    $oversize = @($lineCounts | Where-Object { $_.lines -ge 500 })
    $result.checks += @{ name = 'source-line-limit'; exit_code = [int]($oversize.Count -gt 0) }
    if ($oversize.Count) { throw 'A source file has 500 or more physical lines. See line-counts.json.' }
    $finalManifest = ConvertTo-Json -InputObject @(Get-SourceManifest) -Depth 5
    if ($finalManifest -ne $manifestJson) { throw 'Source changed during checks. Run checks again after edits stop.' }
    $result.status = 'passed-code-checks'
    $exitCode = 0
} catch {
    $result.status = 'failed'
    $result.error = $_.Exception.Message
    Write-Warning $result.error
} finally {
    $result.finished_utc = [DateTime]::UtcNow.ToString('o')
    ConvertTo-Json -InputObject $result -Depth 8 |
        Set-Content -LiteralPath (Join-Path $OutputDirectory 'result.json') -Encoding UTF8
    Write-Output "Verification artifacts: $OutputDirectory"
}
exit $exitCode
