param(
    [string]$Version = "",
    [switch]$SkipBuild,
    [switch]$SkipInstaller
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Push-Location $RepoRoot

try {
    if ([string]::IsNullOrWhiteSpace($Version)) {
        $cargoToml = Get-Content -Raw (Join-Path $RepoRoot "Cargo.toml")
        if ($cargoToml -notmatch '(?ms)\[workspace\.package\].*?^\s*version\s*=\s*"([^"]+)"') {
            throw "Could not find [workspace.package] version in Cargo.toml"
        }
        $Version = $Matches[1]
    }
    $Version = $Version.Trim().TrimStart('v', 'V')

    if (-not $SkipBuild) {
        Write-Host "==> Building EtherEditorRust v$Version (release)..." -ForegroundColor Cyan
        cargo build --release -p ether-app --bin EtherEditorRust --locked
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release failed (exit code $LASTEXITCODE)"
        }
    }

    $ExePath = Join-Path $RepoRoot "target\release\EtherEditorRust.exe"
    $LicensePath = Join-Path $RepoRoot "LICENSE"
    if (-not (Test-Path $ExePath)) {
        throw "Release binary not found at $ExePath"
    }

    $DistDir = Join-Path $RepoRoot "dist"
    if (Test-Path $DistDir) {
        Remove-Item -Recurse -Force $DistDir
    }
    New-Item -ItemType Directory -Path $DistDir | Out-Null

    # 1. Package flat Portable / Auto-Updater ZIP (no top-level wrapper folder)
    $ZipName = "EtherEditorRust-v$Version-windows-x64.zip"
    $ZipPath = Join-Path $DistDir $ZipName
    $StageDir = Join-Path $DistDir "_stage"
    New-Item -ItemType Directory -Path $StageDir | Out-Null
    Copy-Item $ExePath (Join-Path $StageDir "EtherEditorRust.exe")
    if (Test-Path $LicensePath) {
        Copy-Item $LicensePath (Join-Path $StageDir "LICENSE")
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [System.IO.Compression.ZipFile]::CreateFromDirectory(
        $StageDir,
        $ZipPath,
        [System.IO.Compression.CompressionLevel]::Optimal,
        $false
    )
    Remove-Item -Recurse -Force $StageDir
    Write-Host "==> Created $ZipPath" -ForegroundColor Green

    # 2. Package Per-User Inno Setup Installer (auto-detect Inno Setup 7/6)
    $SetupName = "EtherEditorRust-v$Version-Setup.exe"
    $SetupPath = Join-Path $DistDir $SetupName
    if (-not $SkipInstaller) {
        $IsccCmd = Get-Command iscc -ErrorAction SilentlyContinue
        $Candidates = @(
            (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 7\ISCC.exe"),
            "C:\Program Files (x86)\Inno Setup 7\ISCC.exe",
            "C:\Program Files\Inno Setup 7\ISCC.exe",
            (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
            "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
            "C:\Program Files\Inno Setup 6\ISCC.exe"
        )
        $IsccExe = if ($IsccCmd) {
            $IsccCmd.Source
        } else {
            $Candidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
        }

        if ($IsccExe) {
            $IssPath = Join-Path $RepoRoot "installer\EtherEditorRust.iss"
            Write-Host "==> Building Inno Setup installer via $IsccExe..." -ForegroundColor Cyan
            & $IsccExe "/DMyAppVersion=$Version" "/DSourceDir=$RepoRoot\target\release" "/DOutputDir=$DistDir" $IssPath
            if ($LASTEXITCODE -ne 0) {
                throw "ISCC failed (exit code $LASTEXITCODE)"
            }
            Write-Host "==> Created $SetupPath" -ForegroundColor Green
        } else {
            Write-Warning "Inno Setup (ISCC.exe) not found locally - skipped creating $SetupName (GitHub Actions will build it automatically)."
        }
    }

    # 3. Generate SHA256SUMS.txt
    $Artifacts = Get-ChildItem -Path $DistDir -File | Where-Object { $_.Name -ne "SHA256SUMS.txt" } | Sort-Object Name
    $HashLines = foreach ($f in $Artifacts) {
        $h = (Get-FileHash -Path $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "$h  $($f.Name)"
    }
    $SumsPath = Join-Path $DistDir "SHA256SUMS.txt"
    [System.IO.File]::WriteAllLines($SumsPath, $HashLines, [System.Text.UTF8Encoding]::new($false))
    Write-Host "==> Created $SumsPath" -ForegroundColor Green
    Get-Content $SumsPath
}
finally {
    Pop-Location
}
