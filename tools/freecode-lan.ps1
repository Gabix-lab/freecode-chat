<#
.SYNOPSIS
    Elindítja a Freecode (OpenCode) LAN-szerverét a számítógépen, és kiírja
    a telefonos párosításhoz szükséges címet és kódot.

.DESCRIPTION
    A szerver a helyi hálózaton (Wi-Fi) figyel, jelszóval védve. A telefon a
    kiírt egyszer használatos kóddal kapcsolódik, utána saját tokent használ.

.PARAMETER Port
    A szerver portja (alapértelmezés: 4096).

.PARAMETER Directory
    Melyik mappában induljon a szerver (a beszélgetések fájlelérési alapja).

.PARAMETER OnlyCode
    Ne indítson szervert, csak új párosító kódot kérjen a már futótól.

.PARAMETER AddFirewall
    Hozzáadja a Windows tűzfalszabályt a helyi hálózathoz (egyszeri UAC-kérés).

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\freecode-lan.ps1

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\freecode-lan.ps1 -OnlyCode
#>
param(
    [int]$Port = 4096,
    [string]$Directory = $env:USERPROFILE,
    [switch]$OnlyCode,
    [switch]$Stop,
    [switch]$AddFirewall
)

$ErrorActionPreference = "Stop"
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

$stateDir = Join-Path $env:LOCALAPPDATA "FreecodeLan"
$passwordFile = Join-Path $stateDir "password.txt"
$pidFile = Join-Path $stateDir "server.pid"
if (-not (Test-Path $stateDir)) { New-Item -ItemType Directory -Path $stateDir -Force | Out-Null }

function Get-LanAddress {
    $candidates = Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
        Where-Object {
            $_.IPAddress -notlike "127.*" -and
            $_.IPAddress -notlike "169.254*" -and
            $_.InterfaceAlias -notlike "*WSL*" -and
            $_.InterfaceAlias -notlike "*Loopback*"
        } |
        Sort-Object -Property @{ Expression = {
            # A Tailscale cím (100.64.0.0/10) az első: mobilnetről is ez érhető el.
            if ($_.InterfaceAlias -like "*Tailscale*" -or $_.IPAddress -match "^100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.") { 0 }
            elseif ($_.InterfaceAlias -like "*Wi-Fi*" -or $_.InterfaceAlias -like "*Wireless*") { 1 }
            elseif ($_.InterfaceAlias -like "*Ethernet*") { 2 }
            else { 3 }
        } }
    if ($candidates) { return ($candidates | Select-Object -First 1).IPAddress }
    return "127.0.0.1"
}

function Get-OpencodeExe {
    $cmd = Get-Command opencode -ErrorAction SilentlyContinue
    if (-not $cmd) {
        throw "Az 'opencode' parancs nem található. Telepítsd a Freecode-ot, vagy futtasd a szkriptet a gépen, ahol elérhető."
    }
    $path = $cmd.Source
    if ($path -like "*.ps1") {
        $exe = Join-Path (Split-Path $path -Parent) "node_modules\@opencode\cli\bin\opencode.exe"
        if (Test-Path $exe) { return $exe }
    }
    return $path
}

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

function Ensure-FirewallRule([string]$Exe) {
    $existing = Get-NetFirewallRule -DisplayName "Freecode LAN*" -ErrorAction SilentlyContinue
    if ($existing) { return $true }
    Write-Host "Tűzfalszabály hozzáadása a helyi hálózathoz (egyszeri UAC-kérés)..." -ForegroundColor Cyan
    $cmd = "New-NetFirewallRule -DisplayName 'Freecode LAN (opencode)' -Direction Inbound -Action Allow -Program '$Exe' -Profile Private,Domain | Out-Null"
    try {
        Start-Process -FilePath "powershell.exe" -Verb RunAs -Wait `
            -ArgumentList @("-NoProfile", "-Command", $cmd) -ErrorAction Stop
        return $true
    } catch {
        Write-Host "  Nem sikerült: engedélyezd kézzel a(z) $Port portot a tűzfalon." -ForegroundColor Yellow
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

$ip = Get-LanAddress

if ($Stop) {
    if (Test-Path $pidFile) {
        $oldPid = (Get-Content $pidFile -Raw).Trim()
        if ($oldPid) { Stop-Process -Id ([int]$oldPid) -ErrorAction SilentlyContinue }
        Remove-Item $pidFile -Force -ErrorAction SilentlyContinue
    }
    Get-CimInstance Win32_Process -Filter "Name='opencode.exe'" -ErrorAction SilentlyContinue |
        Where-Object { $_.CommandLine -like "*serve*--port $Port*" } |
        ForEach-Object { Stop-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }
    Write-Host "Szerver leállítva." -ForegroundColor Yellow
    return
}

$password = Get-Password

# Ugyanaz az adatbázis, amit a gépen futó Freecode használ: a beszélgetések
# közösek, a telefonon indított chat a gépen is megjelenik.
$desktopData = Join-Path $env:USERPROFILE ".freecode\native\data"
if (Test-Path $desktopData) {
    $env:XDG_DATA_HOME = $desktopData
    $env:XDG_CONFIG_HOME = Join-Path $env:USERPROFILE ".freecode\native\desktop\config"
    $env:XDG_STATE_HOME = Join-Path $env:USERPROFILE ".freecode\native\desktop\state"
    $env:XDG_CACHE_HOME = Join-Path $env:USERPROFILE ".freecode\native\desktop\cache"
}

if (-not $OnlyCode) {
    if (Test-Server -p $Port) {
        Write-Host "A szerver már fut a(z) $Port porton." -ForegroundColor Yellow
    } else {
        $exe = Get-OpencodeExe
        Write-Host "Freecode LAN-szerver indítása ($Port)..." -ForegroundColor Cyan
        $env:OPENCODE_SERVER_PASSWORD = $password
        $process = Start-Process -FilePath $exe `
            -ArgumentList @("serve", "--hostname", "0.0.0.0", "--port", "$Port") `
            -WorkingDirectory $Directory -WindowStyle Minimized -PassThru
        $process.Id | Out-File -FilePath $pidFile -Encoding ascii -NoNewline

        $ok = $false
        for ($i = 0; $i -lt 40; $i++) {
            Start-Sleep -Milliseconds 600
            if (Test-Server -p $Port) { $ok = $true; break }
        }
        if (-not $ok) {
            throw "A szerver nem indult el. Lehet, hogy a(z) $Port port foglalt."
        }
        Write-Host "Szerver fut (PID $($process.Id))." -ForegroundColor Green
    }
}

if ($AddFirewall) {
    Ensure-FirewallRule (Get-OpencodeExe) | Out-Null
}

if (-not (Test-Server -p $Port)) {
    throw "A szerver nem érhető el a(z) $Port porton. Indítsd el a szkriptet kapcsolók nélkül."
}

$pair = $null
try {
    $pair = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/api/pair" -Method Post `
        -Headers @{ Authorization = (Get-BasicAuth $password) } -TimeoutSec 10
} catch {
    throw "Nem sikerült párosító kódot kérni. Valószínűleg más jelszóval fut a szerver – állítsd le (-Stop), majd indítsd újra."
}

$minutes = [Math]::Max(1, [Math]::Round($pair.expires_in / 60))

Write-Host ""
Write-Host "  Freecode Chat  ·  párosítás a telefonnal" -ForegroundColor Magenta
Write-Host "  -----------------------------------------" -ForegroundColor DarkGray
Write-Host ""
Write-Host "  Szerver címe:  " -NoNewline -ForegroundColor Gray
Write-Host "$ip`:$Port" -ForegroundColor Cyan
Write-Host "  Párosító kód:  " -NoNewline -ForegroundColor Gray
Write-Host "$($pair.code)" -ForegroundColor Green
Write-Host ""
Write-Host "  A kód $minutes percig érvényes, és csak egyszer használható." -ForegroundColor DarkGray
Write-Host "  A telefonon a Tailscale legyen bekapcsolva (ugyanaz a fiók)." -ForegroundColor DarkGray
Write-Host "  Ha nem megy, engedélyezd a(z) $Port portot a Windows tűzfalon." -ForegroundColor DarkGray
Write-Host "  Leállítás:  .\tools\freecode-lan.ps1 -Stop" -ForegroundColor DarkGray
Write-Host ""
