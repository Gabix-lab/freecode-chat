<#
.SYNOPSIS
    OpenVPN szerver beallitasa ezen a gepen a Freecode Chat mobilalkalmazashoz.

.DESCRIPTION
    Letrehozza a sajat CA-t, a szerver- es telefon-kulcsokat (ha meg nincsenek)
    a C:\ProgramData\FreecodeVpn mappaban, beallitja az OpenVPN szervert
    (UDP 1194, 10.8.0.0/24), a tuzfal-szabalyokat es ujrainditja az
    OpenVPNService szolgaltatast.

    Admin jog kell hozza: a szkript maga keri el (UAC).

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\openvpn\setup-server.ps1
#>
$ErrorActionPreference = "Stop"

$dir = "C:\ProgramData\FreecodeVpn"
$openvpnDir = "C:\Program Files\OpenVPN"
$openvpnExe = Join-Path $openvpnDir "bin\openvpn.exe"

# --- rendszergazdai jog ellenorzese / elkerese -------------------------------
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Write-Host "Rendszergazdai jog szukseges - ujrainditas emelt szinten (UAC)..."
    Start-Process -FilePath "powershell.exe" -Verb RunAs -Wait -ArgumentList @(
        "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $PSCommandPath
    )
    exit $LASTEXITCODE
}

if (-not (Test-Path $openvpnExe)) {
    throw "Az OpenVPN nincs telepitve ($openvpnDir). Telepitsd: winget install OpenVPNTechnologies.OpenVPN"
}

# --- OpenSSL megkeresese ------------------------------------------------------
$openssl = $null
foreach ($p in @(
    "C:\Program Files\OpenSSL-Win64\bin\openssl.exe",
    "C:\Program Files\Git\usr\bin\openssl.exe"
)) {
    if (Test-Path $p) { $openssl = $p; break }
}
if (-not $openssl) {
    $cmd = Get-Command openssl -ErrorAction SilentlyContinue
    if ($cmd) { $openssl = $cmd.Source }
}
if (-not $openssl) {
    throw "Nem talalhato az openssl. Telepitsd (pl. winget install ShiningLight.OpenSSL) es probald ujra."
}

New-Item -ItemType Directory -Path $dir -Force | Out-Null
Set-Location $dir

function New-KeyAndCert([string]$name, [string]$subject, [string]$ext) {
    & $openssl req -newkey rsa:4096 -nodes -keyout "$name.key" -out "$name.csr" -subj "$subject" 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "$name.csr hiba" }
    Set-Content -Encoding ascii "$name.ext" $ext
    & $openssl x509 -req -in "$name.csr" -CA ca.crt -CAkey ca.key -CAcreateserial `
        -out "$name.crt" -days 3650 -sha256 -extfile "$name.ext" 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "$name.crt hiba" }
}

# --- tanusitvanyok (ha meg nincsenek) -----------------------------------------
if (-not (Test-Path "$dir\ca.crt")) {
    Write-Host "Tanúsítványok generálása (RSA 4096, ez eltarthat par percig)..."
    & $openssl req -x509 -newkey rsa:4096 -nodes -keyout ca.key -out ca.crt -days 3650 `
        -subj "/CN=Freecode VPN CA/O=Freecode/C=HU" 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "CA hiba" }

    New-KeyAndCert "server" "/CN=freecode-vpn-server/O=Freecode/C=HU" @"
basicConstraints=CA:FALSE
keyUsage=digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth
subjectAltName=IP:10.8.0.1
"@
    New-KeyAndCert "phone" "/CN=freecode-phone/O=Freecode/C=HU" @"
basicConstraints=CA:FALSE
keyUsage=digitalSignature,keyEncipherment
extendedKeyUsage=clientAuth
"@
    & $openvpnExe --genkey secret "$dir\ta.key" 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "ta.key hiba" }
}

# --- szerver konfiguracio -----------------------------------------------------
$config = @"
port 1194
proto udp
dev tun
topology subnet
server 10.8.0.0 255.255.255.0
ifconfig-pool-persist "C:/ProgramData/FreecodeVpn/ipp.txt"
ca "C:/ProgramData/FreecodeVpn/ca.crt"
cert "C:/ProgramData/FreecodeVpn/server.crt"
key "C:/ProgramData/FreecodeVpn/server.key"
dh none
ecdh-curve prime256v1
tls-crypt "C:/ProgramData/FreecodeVpn/ta.key"
remote-cert-tls client
data-ciphers AES-256-GCM:CHACHA20-POLY1305:AES-128-GCM
data-ciphers-fallback AES-256-GCM
keepalive 10 120
persist-key
persist-tun
verb 3
status "C:/ProgramData/FreecodeVpn/openvpn-status.log"
log-append "C:/ProgramData/FreecodeVpn/openvpn.log"
max-clients 5
"@
Set-Content -Path "$dir\server.ovpn" -Value $config -Encoding ascii

$configAuto = Join-Path $openvpnDir "config-auto"
New-Item -ItemType Directory -Path $configAuto -Force | Out-Null
Copy-Item "$dir\server.ovpn" (Join-Path $configAuto "freecode.ovpn") -Force

# --- tuzfal -------------------------------------------------------------------
Remove-NetFirewallRule -DisplayName "Freecode OpenVPN (UDP 1194)" -ErrorAction SilentlyContinue
New-NetFirewallRule -DisplayName "Freecode OpenVPN (UDP 1194)" -Direction Inbound -Protocol UDP `
    -LocalPort 1194 -Action Allow -Profile Any | Out-Null

Remove-NetFirewallRule -DisplayName "Freecode Chat a VPN-rol (TCP 4096)" -ErrorAction SilentlyContinue
New-NetFirewallRule -DisplayName "Freecode Chat a VPN-rol (TCP 4096)" -Direction Inbound -Protocol TCP `
    -LocalPort 4096 -RemoteAddress 10.8.0.0/24 -Action Allow -Profile Any | Out-Null

# --- szolgaltatas ujrainditasa ------------------------------------------------
Restart-Service OpenVPNService -Force
Start-Sleep -Seconds 4

$svc = Get-Service OpenVPNService
Write-Host "OpenVPNService: $($svc.Status)"
$ip = Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
    Where-Object { $_.InterfaceAlias -match "OpenVPN" -and $_.IPAddress -eq "10.8.0.1" }
if ($ip) { Write-Host "Szerver VPN-cime: 10.8.0.1 (kesz)" }
else { Write-Host "FIGYELEM: a 10.8.0.1 nem talalhato - nezd meg a logot: $dir\openvpn.log" -ForegroundColor Yellow }
Write-Host ""
Write-Host "Kovetkezo lepes a telefon profilja:"
Write-Host "  powershell -ExecutionPolicy Bypass -File tools\openvpn\make-phone-profile.ps1 -Remote <gep cime>"
