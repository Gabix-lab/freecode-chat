<#
.SYNOPSIS
    Telefonos OpenVPN profil (.ovpn) keszitese a Freecode VPN szerverhez.

.DESCRIPTION
    A C:\ProgramData\FreecodeVpn mappaban levo tanusitvanyokbol es kulcsokbol
    egyetlen .ovpn fajlt keszit, amit a telefonon importalni kell
    (OpenVPN for Android: + -> Import profile).

.PARAMETER Remote
    A szerver cime, amit a telefon eler. LAN-on a gep LAN IP-je
    (pl. 192.168.0.214), mobilnetrol a router nyilvanos cime (portnyitas kell).

.PARAMETER Out
    A kimeneti .ovpn fajl utvonala. Alapertelmezes: C:\ProgramData\FreecodeVpn\phone.ovpn

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\openvpn\make-phone-profile.ps1 -Remote 192.168.0.214
#>
param(
    [Parameter(Mandatory = $true)][string]$Remote,
    [string]$Out = "C:\ProgramData\FreecodeVpn\phone.ovpn",
    [int]$Port = 1194
)
$ErrorActionPreference = "Stop"
$dir = "C:\ProgramData\FreecodeVpn"

foreach ($f in @("ca.crt", "phone.crt", "phone.key", "ta.key")) {
    if (-not (Test-Path (Join-Path $dir $f))) {
        throw "Hianyzik: $dir\$f - elobb futtasd a setup-server.ps1 szkriptet."
    }
}

$ca = (Get-Content "$dir\ca.crt" -Raw).Trim()
$cert = (Get-Content "$dir\phone.crt" -Raw).Trim()
$key = (Get-Content "$dir\phone.key" -Raw).Trim()
$ta = (Get-Content "$dir\ta.key" -Raw).Trim()

$profile = @"
client
dev tun
proto udp
remote $Remote $Port
resolv-retry infinite
nobind
persist-key
persist-tun
remote-cert-tls server
data-ciphers AES-256-GCM:CHACHA20-POLY1305:AES-128-GCM
auth SHA256
verb 3
<ca>
$ca
</ca>
<cert>
$cert
</cert>
<key>
$key
</key>
<tls-crypt>
$ta
</tls-crypt>
"@

Set-Content -Path $Out -Value $profile -Encoding ascii
Write-Host "Elkeszult: $Out ($((Get-Item $Out).Length) bajt)"
Write-Host "Szerver cime a profilban: $Remote`:$Port"
Write-Host "A telefonon: allitsd at a Freecode Chat app cimet a VPN-es cimre (10.8.0.1:4096)."
