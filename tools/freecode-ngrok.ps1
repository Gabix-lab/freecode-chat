<#
.SYNOPSIS
    Elérhetővé teszi a Freecode szervert az ngrok ingyenes csomagjával,
    állandó címmel, mobilnetről is.

.DESCRIPTION
    Az ngrok ingyenes csomagja egy fix, saját címet ad
    (pl. https://sajat-nev.ngrok-free.app), valódi HTTPS-sel. Nem kell
    router-portot nyitni, és a cím nem változik indításonként.

    Egyszeri beállítás:
      1. Regisztrálj az ngrok.com-on (ingyenes, nem kell bankkártya),
      2. másold ki az authtoken-t:
         https://dashboard.ngrok.com/get-started/your-authtoken
      3. futtasd ezt a szkriptet – kéri a tokent (nem látszik gépelés közben),
      4. a dashboardon a Domains menüben lévő címet is be kell írni egyszer.

.PARAMETER Port
    A helyi szerver portja (alapértelmezés: 4096).

.PARAMETER Directory
    Melyik mappában induljon a szerver, ha még nem fut.

.PARAMETER Domain
    Az ngrok-os cím (pl. sajat-nev.ngrok-free.app). Ha megadod, nem kérdezi.

.PARAMETER Token
    Az ngrok authtoken. Ha megadod, nem kérdezi (a naplóba nem kerül bele).

.PARAMETER TokenFromClipboard
    A vágólapon lévő szöveget használja authtokenként. Így elég a dashboardon
    a "Copy" gombra kattintani – gépelés és chat nélkül.

.PARAMETER Stop
    A futó ngrok leállítása.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\freecode-ngrok.ps1

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\freecode-ngrok.ps1 -Stop
#>
param(
    [int]$Port = 4096,
    [string]$Directory = $env:USERPROFILE,
    [string]$Domain = "",
    [string]$Token = "",
    [switch]$TokenFromClipboard,
    [switch]$Stop
)

$ErrorActionPreference = "Stop"
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

$stateDir = Join-Path $env:LOCALAPPDATA "FreecodeLan"
$binDir = Join-Path $stateDir "bin"
$passwordFile = Join-Path $stateDir "password.txt"
$domainFile = Join-Path $stateDir "ngrok-domain.txt"
$tunnelPid = Join-Path $stateDir "ngrok.pid"
$tunnelLog = Join-Path $stateDir "ngrok.log"
$ngrok = Join-Path $binDir "ngrok.exe"
$ngrokConfig = Join-Path $env:LOCALAPPDATA "ngrok\ngrok.yml"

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

# A gépen futó Freecode asztali app ugyanazt az adatbázist használja, amit
# mi is beállítunk: így a telefonon indított beszélgetés a gépen is ott van,
# és a gépen indított chat a telefonon is megjelenik.
function Use-DesktopData {
    $data = Join-Path $env:USERPROFILE ".freecode\native\data"
    if (-not (Test-Path $data)) { return }
    $env:XDG_DATA_HOME = $data
    $env:XDG_CONFIG_HOME = Join-Path $env:USERPROFILE ".freecode\native\desktop\config"
    $env:XDG_STATE_HOME = Join-Path $env:USERPROFILE ".freecode\native\desktop\state"
    $env:XDG_CACHE_HOME = Join-Path $env:USERPROFILE ".freecode\native\desktop\cache"
}

function Stop-Tunnel {
    if (Test-Path $tunnelPid) {
        $oldPid = (Get-Content $tunnelPid -Raw).Trim()
        if ($oldPid) { Stop-Process -Id ([int]$oldPid) -ErrorAction SilentlyContinue }
        Remove-Item $tunnelPid -Force -ErrorAction SilentlyContinue
    }
    Get-Process ngrok -ErrorAction SilentlyContinue | Stop-Process -ErrorAction SilentlyContinue
}

if ($Stop) {
    Stop-Tunnel
    Write-Host "ngrok leállítva." -ForegroundColor Yellow
    return
}

# --- 1. ngrok.exe ---
if (-not (Test-Path $ngrok)) {
    Write-Host "ngrok letöltése (egyszeri, ~33 MB)..." -ForegroundColor Cyan
    $zip = Join-Path $env:TEMP "ngrok-freecode.zip"
    Invoke-WebRequest "https://bin.equinox.io/c/bNyj1mQVY4c/ngrok-v3-stable-windows-amd64.zip" `
        -OutFile $zip -UseBasicParsing -TimeoutSec 300
    Expand-Archive $zip -DestinationPath $binDir -Force
    Remove-Item $zip -Force -ErrorAction SilentlyContinue
}

# --- 2. authtoken ---
$hasToken = $false
if (Test-Path $ngrokConfig) {
    $hasToken = (Get-Content $ngrokConfig -Raw) -match "authtoken:\s*\S+"
}

if (-not $hasToken) {
    if ([string]::IsNullOrWhiteSpace($Token) -and $TokenFromClipboard) {
        $clip = (Get-Clipboard -Raw -ErrorAction SilentlyContinue)
        if ($clip) { $Token = $clip.Trim() }
    }
    if ([string]::IsNullOrWhiteSpace($Token)) {
        Write-Host ""
        Write-Host "  Egyszeri beállítás: ngrok fiók kell (ingyenes)." -ForegroundColor Magenta
        Write-Host ""
        Write-Host "  1) Ha még nincs: https://dashboard.ngrok.com/signup" -ForegroundColor Gray
        Write-Host "  2) Ide lépj be, és kattints a Copy gombra az authtoken mellett:" -ForegroundColor Gray
        Write-Host "     https://dashboard.ngrok.com/get-started/your-authtoken" -ForegroundColor Cyan
        Write-Host ""
        Write-Host "  Illeszd be ide a tokent (gépelés közben nem látszik):" -ForegroundColor Gray
        $secure = Read-Host -AsSecureString
        $Token = [Runtime.InteropServices.Marshal]::PtrToStringAuto(
            [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure)
        ).Trim()
    }
    if ([string]::IsNullOrWhiteSpace($Token)) { throw "Nem adtál meg tokent." }
    & $ngrok config add-authtoken $Token 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Az ngrok nem fogadta el a tokent." }
    Write-Host "  Token elmentve." -ForegroundColor Green
}

# --- 3. állandó cím (nem kötelező megadni) ---
if ([string]::IsNullOrWhiteSpace($Domain) -and (Test-Path $domainFile)) {
    $Domain = (Get-Content $domainFile -Raw).Trim()
}
$Domain = ($Domain -replace "^https?://", "").TrimEnd("/")

# --- 4. helyi szerver ---
# A gépen futó Freecode adatbázisát használjuk, hogy a beszélgetések közösek
# legyenek: amit a telefonon indítasz, az a gépen is megjelenik.
Use-DesktopData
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

# --- 5. ngrok indítása ---
function Start-Ngrok {
    param([string]$UseDomain)
    Stop-Tunnel
    if (Test-Path $tunnelLog) { Remove-Item $tunnelLog -Force -ErrorAction SilentlyContinue }
    $ngArgs = @("http", "$Port")
    if ($UseDomain) { $ngArgs += @("--url", "https://$UseDomain") }
    $ngArgs += @("--log", $tunnelLog, "--log-format", "json")
    $p = Start-Process -FilePath $ngrok -ArgumentList $ngArgs -WindowStyle Hidden -PassThru
    $p.Id | Out-File -FilePath $tunnelPid -Encoding ascii -NoNewline
    return $p
}

function Wait-Url {
    param($Proc)
    for ($i = 0; $i -lt 45; $i++) {
        Start-Sleep -Milliseconds 700
        if ($Proc.HasExited) { return $null }
        if (Test-Path $tunnelLog) {
            $match = Select-String -Path $tunnelLog -Pattern "https://[a-z0-9.-]+\.ngrok[a-z.-]*" -ErrorAction SilentlyContinue |
                Select-Object -First 1
            if ($match) { return $match.Matches[0].Value }
        }
    }
    return $null
}

# Ha az alagút már fut és él, nem indítjuk újra (a telefon kapcsolata megmarad).
function Test-TunnelAlive {
    param([string]$HostName)
    if ([string]::IsNullOrWhiteSpace($HostName)) { return $false }
    # Az alagút néhány másodpercig még 502-t adhat, amíg újracsatlakozik.
    for ($try = 0; $try -lt 4; $try++) {
        try {
            $r = Invoke-WebRequest "https://$HostName/api/info" -TimeoutSec 8 -UseBasicParsing
            if ($r.StatusCode -eq 200) { return $true }
        } catch {
            $resp = $_.Exception.Response
            if ($resp) {
                $code = 0
                try { $code = [int]$resp.StatusCode } catch { $code = 0 }
                if ($code -eq 401 -or $code -eq 200) { return $true }
            }
        }
        Start-Sleep -Seconds 3
    }
    return $false
}

# Az alagút ugyanarra a helyi portra mutat-e, amerre most menni akarunk.
# Ha közben másik szerverre váltunk (pl. a gépen futó Freecode-ra), újra kell indítani.
function Test-TunnelTarget {
    param([string]$HostName, [int]$Port)
    try {
        $r = Invoke-RestMethod "http://127.0.0.1:4040/api/tunnels" -TimeoutSec 5
        foreach ($t in $r.tunnels) {
            if ($t.public_url -like "*$HostName*" -and $t.config.addr -match ":$Port$") { return $true }
        }
    } catch { }
    return $false
}

$publicUrl = $null
if ($Domain -and (Get-Process ngrok -ErrorAction SilentlyContinue) -and (Test-TunnelTarget $Domain $Port)) {
    Write-Host "Meglévő alagút ellenőrzése..." -ForegroundColor DarkGray
    if (Test-TunnelAlive $Domain) {
        $publicUrl = "https://$Domain"
        Write-Host "  Az alagút már fut, nem indítom újra." -ForegroundColor Yellow
    }
}

if (-not $publicUrl) {
    Write-Host "ngrok indítása..." -ForegroundColor Cyan
    $proc = Start-Ngrok -UseDomain $Domain
    $publicUrl = Wait-Url -Proc $proc

    # Ha a megadott cím nem használható (pl. nem a fiókhoz tartozik), sima indítás.
    if (-not $publicUrl -and $Domain) {
        $errText = (Get-Content $tunnelLog -Raw -ErrorAction SilentlyContinue)
        if ($errText -match "ERR_NGROK_|not reserved|does not belong") {
            Write-Host "  A megadott cím nem használható ezzel a fiókkal – automatikus cím." -ForegroundColor Yellow
            Remove-Item $domainFile -Force -ErrorAction SilentlyContinue
            $Domain = ""
            $proc = Start-Ngrok -UseDomain ""
            $publicUrl = Wait-Url -Proc $proc
        }
    }
}

if (-not $publicUrl) {
    $err = Get-Content $tunnelLog -ErrorAction SilentlyContinue | Select-Object -Last 3
    Write-Host ""
    Write-Host "  Nem sikerült elindítani az ngrokot." -ForegroundColor Red
    if ($err) { $err | ForEach-Object { Write-Host "  $_" -ForegroundColor DarkGray } }
    Write-Host ""
    Write-Host "  Ha a token hibás:  & `"$ngrok`" config add-authtoken <token>" -ForegroundColor Yellow
    Stop-Tunnel
    return
}

$Domain = ($publicUrl -replace "^https?://", "").TrimEnd("/")
$Domain | Out-File -FilePath $domainFile -Encoding ascii -NoNewline

$password = Get-Password
$pair = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/api/pair" -Method Post `
    -Headers @{ Authorization = (Get-BasicAuth $password) } -TimeoutSec 10
$minutes = [Math]::Max(1, [Math]::Round($pair.expires_in / 60))

Write-Host ""
Write-Host "  Freecode Chat  ·  ngrok (állandó cím)" -ForegroundColor Magenta
Write-Host "  -----------------------------------------" -ForegroundColor DarkGray
Write-Host ""
Write-Host "  Szerver címe:  " -NoNewline -ForegroundColor Gray
Write-Host $Domain -ForegroundColor Cyan
Write-Host "  Párosító kód:  " -NoNewline -ForegroundColor Gray
Write-Host "$($pair.code)" -ForegroundColor Green
Write-Host ""
Write-Host "  Ez a cím állandó, mobilnetről is elérhető, HTTPS-en." -ForegroundColor DarkGray
Write-Host "  A kód $minutes percig érvényes. Ha már párosított vagy, elég a címet" -ForegroundColor DarkGray
Write-Host "  beírni a Kapcsolat képernyőn, kód nélkül." -ForegroundColor DarkGray
Write-Host "  Leállítás:  .\tools\freecode-ngrok.ps1 -Stop" -ForegroundColor DarkGray
Write-Host ""
