<#
.SYNOPSIS
    Elérhetővé teszi a Freecode szervert a playit.gg-n keresztül, állandó
    címmel, mobilnetről is.

.DESCRIPTION
    A playit.gg egy alagút-szolgáltatás: nem kell router-portot nyitni, és a
    címed nem változik minden indításnál (a Cloudflare gyors-alagúttal
    ellentétben).

    Egyszeri beállítás kell hozzá (playit.gg fiók):
      1. futtasd ezt a szkriptet,
      2. nyisd meg a kiírt hivatkozást, jelentkezz be, és hagyd jóvá az agentet,
      3. a playit.gg oldalon hozz létre egy TCP alagutat:
         helyi cím 127.0.0.1, helyi port 4096,
      4. a kapott címet (pl. szep-szavak.playit.gg:12345) írd be a telefonon.

    A szerver ezután ugyanúgy fut a gépeden, csak a playit továbbítja a
    forgalmat. A gépnek tehát be kell lennie kapcsolva.

.PARAMETER Port
    A helyi szerver portja (alapértelmezés: 4096).

.PARAMETER Directory
    Melyik mappában induljon a szerver, ha még nem fut.

.PARAMETER Stop
    A playit daemon leállítása.

.PARAMETER Secret
    Ha már van playit secret kulcsod, megadhatod itt (nem kell az újrapárosítás).

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\freecode-playit.ps1

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\freecode-playit.ps1 -Stop
#>
param(
    [int]$Port = 4096,
    [string]$Directory = $env:USERPROFILE,
    [string]$Secret = "",
    [switch]$Stop
)

$ErrorActionPreference = "Stop"
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

$stateDir = Join-Path $env:LOCALAPPDATA "FreecodeLan"
$binDir = Join-Path $stateDir "bin"
$passwordFile = Join-Path $stateDir "password.txt"
$secretFile = Join-Path $stateDir "playit-secret.txt"
$daemonPid = Join-Path $stateDir "playitd.pid"
$daemonLog = Join-Path $stateDir "playitd.log"
$cli = Join-Path $binDir "playit.exe"
$daemon = Join-Path $binDir "playitd.exe"

New-Item -ItemType Directory -Path $binDir -Force | Out-Null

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

function Get-PlayitBinaries {
    if ((Test-Path $cli) -and (Test-Path $daemon)) { return }
    Write-Host "playit letöltése (egyszeri, ~10 MB)..." -ForegroundColor Cyan
    $rel = Invoke-RestMethod "https://api.github.com/repos/playit-cloud/playit-agent/releases/latest" `
        -Headers @{ "User-Agent" = "freecode-chat" } -TimeoutSec 30
    $cliAsset = $rel.assets | Where-Object { $_.name -like "playit-windows-*-signed.exe" } | Select-Object -First 1
    $daemonAsset = $rel.assets | Where-Object { $_.name -like "playitd-windows-*-signed.exe" } | Select-Object -First 1
    if (-not $cliAsset -or -not $daemonAsset) { throw "Nem találtam a playit Windows kiadását." }
    Invoke-WebRequest $cliAsset.browser_download_url -OutFile $cli -UseBasicParsing -TimeoutSec 300
    Invoke-WebRequest $daemonAsset.browser_download_url -OutFile $daemon -UseBasicParsing -TimeoutSec 300
}

function Stop-Playit {
    if (Test-Path $daemonPid) {
        $oldPid = (Get-Content $daemonPid -Raw).Trim()
        if ($oldPid) { Stop-Process -Id ([int]$oldPid) -ErrorAction SilentlyContinue }
        Remove-Item $daemonPid -Force -ErrorAction SilentlyContinue
    }
    Get-Process playitd,playit -ErrorAction SilentlyContinue | Stop-Process -ErrorAction SilentlyContinue
}

if ($Stop) {
    Stop-Playit
    Write-Host "Playit alagút leállítva." -ForegroundColor Yellow
    return
}

Get-PlayitBinaries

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

# --- 2. playit secret ---
$secretKey = $Secret.Trim()
if ([string]::IsNullOrWhiteSpace($secretKey) -and (Test-Path $secretFile)) {
    $secretKey = (Get-Content $secretFile -Raw).Trim()
}

if ([string]::IsNullOrWhiteSpace($secretKey)) {
    $claimCode = (& $cli claim generate 2>&1 | Out-String).Trim()
    if ([string]::IsNullOrWhiteSpace($claimCode)) { throw "Nem sikerült claim kódot generálni." }
    $claimUrl = (& $cli claim url $claimCode --name "Freecode Chat" 2>&1 | Out-String).Trim()
    Write-Host ""
    Write-Host "  Egyszeri beállítás kell (playit.gg fiók)." -ForegroundColor Magenta
    Write-Host ""
    Write-Host "  1) Nyisd meg ezt a hivatkozást, és hagyd jóvá az agentet:" -ForegroundColor Gray
    Write-Host "     $claimUrl" -ForegroundColor Cyan
    Write-Host ""
    Write-Host "  2) A playit.gg oldalon: Tunnels -> Add tunnel" -ForegroundColor Gray
    Write-Host "     Típus: TCP (Custom / Other)   Helyi cím: 127.0.0.1   Port: $Port" -ForegroundColor Gray
    Write-Host "     A kapott címet (pl. xxx.playit.gg:12345) írd be a telefonon." -ForegroundColor Gray
    Write-Host ""
    Write-Host "  Várom a jóváhagyást (max. 5 perc)..." -ForegroundColor DarkGray
    $secretKey = (& $cli claim exchange $claimCode --wait 300 2>&1 | Out-String).Trim()
    if ([string]::IsNullOrWhiteSpace($secretKey) -or $secretKey -match "\s") {
        throw "Nem kaptam meg a secret kulcsot. Nyisd meg újra a hivatkozást, vagy add meg kézzel: -Secret <kulcs>"
    }
    $secretKey | Out-File -FilePath $secretFile -Encoding ascii -NoNewline
    Write-Host "  Secret kulcs elmentve." -ForegroundColor Green
}

# --- 3. daemon indítása ---
Stop-Playit
if (Test-Path $daemonLog) { Remove-Item $daemonLog -Force -ErrorAction SilentlyContinue }
Write-Host "Playit daemon indítása..." -ForegroundColor Cyan
$proc = Start-Process -FilePath $daemon `
    -ArgumentList @("--secret", $secretKey, "--log-path", $daemonLog) `
    -WindowStyle Hidden -PassThru
$proc.Id | Out-File -FilePath $daemonPid -Encoding ascii -NoNewline
Start-Sleep -Seconds 5

if ($proc.HasExited) {
    $err = Get-Content $daemonLog -ErrorAction SilentlyContinue | Select-Object -Last 3
    throw "A playit daemon leállt. $($err -join ' ')"
}

$addresses = @()
if (Test-Path $daemonLog) {
    $addresses = Select-String -Path $daemonLog -Pattern "([a-z0-9-]+\.playit\.gg:\d+)" -AllMatches -ErrorAction SilentlyContinue |
        ForEach-Object { $_.Matches } | ForEach-Object { $_.Value } | Select-Object -Unique
}

$password = Get-Password
$pair = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/api/pair" -Method Post `
    -Headers @{ Authorization = (Get-BasicAuth $password) } -TimeoutSec 10
$minutes = [Math]::Max(1, [Math]::Round($pair.expires_in / 60))

Write-Host ""
Write-Host "  Freecode Chat  ·  playit.gg alagút" -ForegroundColor Magenta
Write-Host "  -----------------------------------------" -ForegroundColor DarkGray
Write-Host ""
Write-Host "  Állapot: " -NoNewline -ForegroundColor Gray
Write-Host "fut (PID $($proc.Id))" -ForegroundColor Green
if ($addresses.Count -gt 0) {
    Write-Host "  Alagút címe:  " -NoNewline -ForegroundColor Gray
    Write-Host ($addresses -join ", ") -ForegroundColor Cyan
}
Write-Host "  Párosító kód:  " -NoNewline -ForegroundColor Gray
Write-Host "$($pair.code)" -ForegroundColor Green
Write-Host ""
Write-Host "  A kód $minutes percig érvényes." -ForegroundColor DarkGray
Write-Host "  Ha az alagút címe nem jelent meg: a playit.gg oldalon hozz létre" -ForegroundColor DarkGray
Write-Host "  TCP alagutat ide: 127.0.0.1:$Port, majd indítsd újra ezt a szkriptet." -ForegroundColor DarkGray
Write-Host "  Leállítás:  .\tools\freecode-playit.ps1 -Stop" -ForegroundColor DarkGray
Write-Host ""
