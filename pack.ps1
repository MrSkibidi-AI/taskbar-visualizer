param(
    [Parameter(Mandatory = $true)]
    [string]$Version,

    # URL of the Velopack update feed (normally a public GitHub repo).
    # Baked into the exe so installed copies auto-update without config edits.
    [string]$UpdateUrl = "",

    # GitHub repository URL, required with -Publish.
    [string]$RepoUrl = "",

    [string]$Token = $env:GITHUB_TOKEN,

    [switch]$Publish
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Push-Location $root

try {
    # Prefer a per-user .NET SDK (dotnet-install.ps1) if one exists.
    $localDotnet = Join-Path $env:USERPROFILE ".dotnet"
    if (Test-Path (Join-Path $localDotnet "dotnet.exe")) {
        $env:DOTNET_ROOT = $localDotnet
        $env:Path = "$localDotnet;$localDotnet\tools;$env:Path"
    }

    if ($UpdateUrl -eq "" -and $RepoUrl -ne "") {
        $UpdateUrl = $RepoUrl
    }
    if ($UpdateUrl -ne "") {
        $env:TASKBAR_VISUALIZER_UPDATE_URL = $UpdateUrl
    } else {
        Remove-Item Env:\TASKBAR_VISUALIZER_UPDATE_URL -ErrorAction SilentlyContinue
    }

    $stopped = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $buildLog = Join-Path $env:TEMP "taskbar-visualizer-build.log"
    cargo build --release 2>&1 | Out-File $buildLog -Encoding utf8
    $exit = $LASTEXITCODE
    $ErrorActionPreference = $stopped
    if ($exit -ne 0) {
        Get-Content $buildLog | Select-Object -Last 40
        throw "cargo build failed"
    }

    $dist = Join-Path $root "dist"
    if (Test-Path $dist) { Remove-Item $dist -Recurse -Force }
    New-Item -ItemType Directory $dist | Out-Null
    Copy-Item "target\release\TaskbarVisualizer.exe" $dist

    if (-not (Get-Command vpk -ErrorAction SilentlyContinue)) {
        throw "vpk not found. Install the .NET 8 SDK, then run: dotnet tool install -g vpk"
    }

    $ErrorActionPreference = "Continue"
    vpk pack `
        -u TaskbarVisualizer `
        -v $Version `
        -r win-x64 `
        -p $dist `
        -e TaskbarVisualizer.exe `
        --packTitle "Taskbar Visualizer" `
        --packAuthors "Taskbar Visualizer" `
        --icon assets/taskbar-visualizer.ico `
        --instLocation PerUser
    $exit = $LASTEXITCODE
    $ErrorActionPreference = $stopped
    if ($exit -ne 0) { throw "vpk pack failed" }

    if ($Publish) {
        if ($RepoUrl -eq "") { throw "-RepoUrl is required with -Publish" }
        if ($Token -eq "") { throw "Set GITHUB_TOKEN or pass -Token with -Publish" }

        $ErrorActionPreference = "Continue"
        vpk upload github `
            --outputDir Releases `
            --repoUrl $RepoUrl `
            --token $Token `
            --publish `
            --releaseName "Taskbar Visualizer $Version" `
            --tag "v$Version"
        $exit = $LASTEXITCODE
        $ErrorActionPreference = $stopped
        if ($exit -ne 0) { throw "vpk upload failed" }
    }

    Write-Host ""
    Write-Host "Packages: $root\Releases"
} finally {
    Pop-Location
}
