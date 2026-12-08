<#
.SYNOPSIS
    Elérhetővé teszi a Freecode szervert bárhonnan (mobilnetről is) egy
    Cloudflare alagúton keresztül.

.DESCRIPTION
    Nem kell router-portot nyitni és tűzfalszabályt sem módosítani: a
    cloudflared kifelé kapcsolódik, és egy https://...trycloudflare.com címet ad.
    Ezt a címet írd be a telefonon a "Szerver címe" mezőbe.

    FONTOS: az alagút publikus. Aki ismeri a címet ÉS a jelszót, az a gépeden
    parancsokat futtathat. A jelszó véletlen generált és csak a gépen van, de
    az alagutat használat után állítsd le.

.PARAMETER Port
    A helyi szerver portja (alapértelmezés: 4096).

.PARAMETER Directory
    Melyik mappában induljon a szerver, ha még nem fut.

.PARAMETER Stop
    A futó alagút leállítása.

.PARAMETER Background
    Ne várjon Enterre: az alagút fusson tovább a leállításig.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\freecode-remote.ps1

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\freecode-remote.ps1 -Stop
#>
param(
    [int]$Port = 4096,
    [string]$Directory = $env:USERPROFILE,
    [switch]$Stop,
    [switch]$Background
)

$ErrorActionPreference = "Stop"
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

$stateDir = Join-Path $env:LOCALAPPDATA "FreecodeLan"
$passwordFile = Join-Path $stateDir "password.txt"
$tunnelPidFile = Join-Path $stateDir "tunnel.pid"
$tunnelLog = Join-Path $stateDir "tunnel.log"
$cloudflared = Join-Path $PSScriptRoot "bin\cloudflared.exe"

if (-not (Test-Path $stateDir)) { New-Item -ItemType Directory -Path $stateDir -Force | Out-Null }

function Test-Server {
    param([int]$p)
    try {
        $null = Invoke-RestMethod -Uri "http://127.0.0.1:$p/api/info" -TimeoutSec 2 -ErrorAction Stop
        return $true
    } catch {
        if ($_.Exception.Response -and $_.Exception.Response.StatusCode.value__ -eq 401) { return $true }
        return $false
    }
}

function Get-Password {
    if (Test-Path $passwordFile) {
        $stored = (Get-Content $passwordFile -Raw).Trim()
        if ($stored) { return $stored }
    }
    $bytes = New-Object byte[] 24
    [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
    $pw = [Convert]::ToBase64String($bytes).Replace("+", "").Replace("/", "").TrimEnd("=")
    $pw | Out-File -FilePath $passwordFile -Encoding ascii -NoNewline
    return $pw
}

function Get-BasicAuth([string]$Password) {
    return "Basic " + [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes("opencode:$Password"))
}

function Stop-Tunnel {
    if (Test-Path $tunnelPidFile) {
        $oldPid = (Get-Content $tunnelPidFile -Raw).Trim()
        if ($oldPid) { Stop-Process -Id ([int]$oldPid) -ErrorAction SilentlyContinue }
        Remove-Item $tunnelPidFile -Force -ErrorAction SilentlyContinue
    }
    Get-Process cloudflared -ErrorAction SilentlyContinue | Stop-Process -ErrorAction SilentlyContinue
}

if ($Stop) {
    Stop-Tunnel
    Write-Host "Alagút leállítva. A szerver tovább fut a helyi hálózaton." -ForegroundColor Yellow
    return
}

# --- 1. Helyi szerver ---
if (-not (Test-Server -p $Port)) {
    $cmd = Get-Command opencode -ErrorAction SilentlyContinue
    if (-not $cmd) { throw "Az 'opencode' parancs nem található ezen a gépen." }
    $exe = $cmd.Source
    if ($exe -like "*.ps1") {
        $candidate = Join-Path (Split-Path $exe -Parent) "node_modules\@opencode\cli\bin\opencode.exe"
        if (Test-Path $candidate) { $exe = $candidate }
    }

    Write-Host "Freecode szerver indítása ($Port)..." -ForegroundColor Cyan
    $env:OPENCODE_SERVER_PASSWORD = Get-Password
    $server = Start-Process -FilePath $exe `
        -ArgumentList @("serve", "--hostname", "127.0.0.1", "--port", "$Port") `
        -WorkingDirectory $Directory -WindowStyle Hidden -PassThru
    $server.Id | Out-File -FilePath (Join-Path $stateDir "server.pid") -Encoding ascii -NoNewline

    $ok = $false
    for ($i = 0; $i -lt 40; $i++) {
        Start-Sleep -Milliseconds 600
        if (Test-Server -p $Port) { $ok = $true; break }
    }
    if (-not $ok) { throw "A szerver nem indult el a(z) $Port porton." }
} else {
    Write-Host "A szerver már fut ($Port)." -ForegroundColor Yellow
}

# --- 2. cloudflared ---
if (-not (Test-Path $cloudflared)) {
    $binDir = Split-Path $cloudflared -Parent
    if (-not (Test-Path $binDir)) { New-Item -ItemType Directory -Path $binDir -Force | Out-Null }
    Write-Host "cloudflared letöltése (egyszeri, ~53 MB)..." -ForegroundColor Cyan
    Invoke-WebRequest -Uri "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe" `
        -OutFile $cloudflared -UseBasicParsing
}

Stop-Tunnel
if (Test-Path $tunnelLog) { Remove-Item $tunnelLog -Force -ErrorAction SilentlyContinue }

Write-Host "Alagút indítása..." -ForegroundColor Cyan
$env:TUNNEL_URL_PLACEHOLDER = ""
$tunnel = Start-Process -FilePath $cloudflared `
    -ArgumentList @("tunnel", "--url", "http://127.0.0.1:$Port", "--no-autoupdate") `
    -RedirectStandardError $tunnelLog -RedirectStandardOutput (Join-Path $stateDir "tunnel.out") `
    -WindowStyle Hidden -PassThru
$tunnel.Id | Out-File -FilePath $tunnelPidFile -Encoding ascii -NoNewline

$publicUrl = $null
for ($i = 0; $i -lt 60; $i++) {
    Start-Sleep -Milliseconds 700
    if (Test-Path $tunnelLog) {
        $match = Select-String -Path $tunnelLog -Pattern "https://[a-z0-9-]+\.trycloudflare\.com" -ErrorAction SilentlyContinue |
            Select-Object -First 1
        if ($match) { $publicUrl = $match.Matches[0].Value; break }
    }
    if ($tunnel.HasExited) { break }
}

if (-not $publicUrl) {
    throw "Nem sikerült alagút-címet kapni. Nézd meg: $tunnelLog"
}

$password = Get-Password
$pair = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/api/pair" -Method Post `
    -Headers @{ Authorization = (Get-BasicAuth $password) } -TimeoutSec 10
$minutes = [Math]::Max(1, [Math]::Round($pair.expires_in / 60))

$host_ = ($publicUrl -replace "^https?://", "")

Write-Host ""
Write-Host "  Freecode Chat  ·  távoli elérés" -ForegroundColor Magenta
Write-Host "  -----------------------------------------" -ForegroundColor DarkGray
Write-Host ""
Write-Host "  Szerver címe:  " -NoNewline -ForegroundColor Gray
Write-Host $host_ -ForegroundColor Cyan
Write-Host "  Párosító kód:  " -NoNewline -ForegroundColor Gray
Write-Host "$($pair.code)" -ForegroundColor Green
Write-Host ""
Write-Host "  Ez a cím mobilnetről is elérhető, portnyitás nélkül." -ForegroundColor DarkGray
Write-Host "  A kód $minutes percig érvényes. Ha már párosított vagy, elég a címet" -ForegroundColor DarkGray
Write-Host "  átírni a Kapcsolat képernyőn, kód nélkül." -ForegroundColor DarkGray
Write-Host ""
Write-Host "  FIGYELEM: az alagút publikus. A jelszó védi, de használat után" -ForegroundColor Yellow
Write-Host "  állítsd le:  .\tools\freecode-remote.ps1 -Stop" -ForegroundColor Yellow
Write-Host ""
Write-Host "  A cím minden indításnál új. Az ablakot hagyd nyitva, Enter = leállítás." -ForegroundColor DarkGray

if (-not $Background) {
    Read-Host | Out-Null
    Stop-Tunnel
    Write-Host "Alagút leállítva." -ForegroundColor Yellow
} else {
    Write-Host "  Az alagút a háttérben fut. Leállítás: .\tools\freecode-remote.ps1 -Stop" -ForegroundColor DarkGray
}
