param()

$ErrorActionPreference = 'Stop'
$packagePath = (Resolve-Path -LiteralPath $PSScriptRoot).Path.TrimEnd('\')
$installPath = Join-Path $env:LOCALAPPDATA 'Programs\OMNIA'
$installPath = [System.IO.Path]::GetFullPath($installPath).TrimEnd('\')

if (-not (Test-Path -LiteralPath (Join-Path $packagePath 'omnia.exe'))) {
    throw 'omnia.exe was not found. Run this installer from the extracted Windows release folder.'
}

if ($packagePath.Equals($installPath, [System.StringComparison]::OrdinalIgnoreCase)) {
    Write-Host "OMNIA is already installed at $installPath."
    exit 0
}

New-Item -ItemType Directory -Path $installPath -Force | Out-Null
$keepConfig = Test-Path -LiteralPath (Join-Path $installPath 'config.toml')

Get-ChildItem -LiteralPath $packagePath -File | ForEach-Object {
    if ($keepConfig -and $_.Name -eq 'config.toml') {
        return
    }
    Copy-Item -LiteralPath $_.FullName -Destination $installPath -Force
}

$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
$pathEntries = @($userPath -split ';' | Where-Object { $_.Trim() })
$pathExists = $pathEntries | Where-Object {
    [System.IO.Path]::GetFullPath($_).TrimEnd('\').Equals(
        $installPath,
        [System.StringComparison]::OrdinalIgnoreCase
    )
}

if (-not $pathExists) {
    $updatedPath = (@($pathEntries) + $installPath) -join ';'
    [Environment]::SetEnvironmentVariable('Path', $updatedPath, 'User')
}

if (($env:Path -split ';') -notcontains $installPath) {
    $env:Path = "$installPath;$env:Path"
}

Write-Host "OMNIA installed to $installPath"
Write-Host 'Close and reopen your terminal, then run: omnia'
Write-Host "Configuration: $(Join-Path $installPath 'config.toml')"
