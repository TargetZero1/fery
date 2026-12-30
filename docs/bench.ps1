param(
    [string]$Bin = "",
    [string]$OutJson = ""
)

$ErrorActionPreference = "Stop"

if (-not $Bin) {
    $candidates = @(
        (Join-Path $PSScriptRoot "..\target\release\fery.exe"),
        (Join-Path $PSScriptRoot "..\release\v0.7.0\fery-cli.exe")
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) { $Bin = (Resolve-Path $c).Path; break }
    }
}

if (-not $Bin -or -not (Test-Path $Bin)) {
    throw "Could not find fery CLI binary. Build with 'cargo build --release -p fery-cli' or pass -Bin <path>."
}

$repoRoot = Split-Path -Parent $PSScriptRoot
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("fery-bench-" + [Guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory -Path $tmp | Out-Null

try {
    $srcTree = Join-Path $tmp "src"
    $dstTree = Join-Path $tmp "dst"
    $syncTree = Join-Path $tmp "sync"
    New-Item -ItemType Directory -Path $srcTree | Out-Null
    New-Item -ItemType Directory -Path $dstTree | Out-Null
    New-Item -ItemType Directory -Path $syncTree | Out-Null

    $buf = New-Object byte[] (64 * 1024)
    for ($i = 0; $i -lt 50; $i++) {
        $buf[0] = [byte]($i -band 0xff)
        [System.IO.File]::WriteAllBytes((Join-Path $srcTree ("file_{0:D3}.bin" -f $i)), $buf)
    }
    Copy-Item (Join-Path $srcTree "file_00*.bin") $syncTree -Force

    function Measure-Median {
        param(
            [string]$Label,
            [scriptblock]$Action,
            [int]$Runs = 3
        )
        & $Action | Out-Null
        $times = @()
        for ($i = 0; $i -lt $Runs; $i++) {
            $sw = [System.Diagnostics.Stopwatch]::StartNew()
            & $Action | Out-Null
            $sw.Stop()
            $times += [math]::Round($sw.Elapsed.TotalMilliseconds, 1)
        }
        $sorted = $times | Sort-Object
        $median = $sorted[[int][math]::Floor($sorted.Count / 2)]
        [pscustomobject]@{
            Operation = $Label
            MedianMs  = $median
            RunsMs    = ($times -join ", ")
        }
    }

    function Invoke-McpRoundTrip {
        $payload = '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"_meta":{"protocolVersion":"2026-07-28"}}}'
        $payload | & $Bin mcp --root $srcTree | Out-Null
    }

    $sshFix = Join-Path $repoRoot "fixtures\importers\ssh_config"
    $awsFix = Join-Path $repoRoot "fixtures\importers\aws_config"
    $fzFix  = Join-Path $repoRoot "fixtures\importers\filezilla_sitemanager.xml"

    $results = @(
        (Measure-Median "Import SSH config (dry-run)" {
            & $Bin import --from ssh --path $sshFix
        })
        (Measure-Median "Import AWS/R2 config (dry-run)" {
            & $Bin import --from aws --path $awsFix
        })
        (Measure-Median "Import FileZilla XML (strip passwords)" {
            & $Bin import --from filezilla --path $fzFix
        })
        (Measure-Median "List 50-file directory" {
            & $Bin ls $srcTree
        })
        (Measure-Median "MCP tools/list (stateless 2026-07-28)" {
            Invoke-McpRoundTrip
        })
        (Measure-Median "Sync diff 50 vs 10 files (BLAKE3)" {
            & $Bin sync $srcTree $syncTree --verify
        })
        (Measure-Median "Sync diff 50 vs 10 --exclude globs" {
            & $Bin sync $srcTree $syncTree --verify --exclude "file_04*.bin" --exclude "*.log"
        })
        (Measure-Median "Shell completions (powershell)" {
            & $Bin completions powershell
        })
        (Measure-Median "Copy 50x64 KiB parallel=8 (BLAKE3)" {
            & $Bin cp $srcTree $dstTree --parallel 8 --verify
        })
        (Measure-Median "Copy 50x64 KiB --bandwidth 4M --checkpoint" {
            $ckpt = Join-Path $tmp ("cp-" + [Guid]::NewGuid().ToString("N").Substring(0, 6) + ".ckpt.json")
            & $Bin cp $srcTree $dstTree --parallel 8 --verify --bandwidth 4M --checkpoint $ckpt
        })
        (Measure-Median "Bench 200x64 KiB parallel=1 (BLAKE3)" {
            & $Bin bench --files 200 --size-kb 64 --parallel 1
        })
        (Measure-Median "Bench 200x64 KiB parallel=8 (BLAKE3)" {
            & $Bin bench --files 200 --size-kb 64 --parallel 8
        })
    )

    $binName = [System.IO.Path]::GetFileName($Bin)
    $binVersion = (& $Bin --version).Trim()
    $binSizeMb = [math]::Round((Get-Item $Bin).Length / 1MB, 2)
    Write-Output "Fery CLI Benchmark (median of 3 runs, Windows x64 --release)"
    Write-Output "Version: $binVersion | Binary: $binName ($binSizeMb MB)"
    Write-Output ""
    $results | Format-Table -AutoSize

    if ($OutJson) {
        $doc = [ordered]@{
            timestamp_utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
            version       = $binVersion
            binary        = $binName
            binary_mb     = $binSizeMb
            platform      = "windows-x64"
            runs          = 3
            results       = $results
        }
        $json = $doc | ConvertTo-Json -Depth 4
        $resolvedOut = if ([System.IO.Path]::IsPathRooted($OutJson)) { $OutJson } else { Join-Path (Get-Location).Path $OutJson }
        [System.IO.File]::WriteAllText($resolvedOut, $json + "`n", (New-Object System.Text.UTF8Encoding($false)))
        Write-Output "Wrote benchmark JSON to $resolvedOut"
    }
}
finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
