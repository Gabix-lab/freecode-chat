# Freecode Chat - teszt-erintes seged (adb-n keresztul).
#
# Elotte a telefonon fusson az app, es a gepen:
#   adb forward tcp:47123 tcp:47123
#
# Hasznalat (a koordinatak a screencap kep 720x1600-as pontjai):
#   .\tools\erintes.ps1 info
#   .\tools\erintes.ps1 tap 360 690
#   .\tools\erintes.ps1 long 360 690 1100
#   .\tools\erintes.ps1 drag 360 1000 360 400 350
#   .\tools\erintes.ps1 text "Szia"
#   .\tools\erintes.ps1 settext "Uj szoveg"
#   .\tools\erintes.ps1 clear
#
# Mas port: a FREECODE_INPUT_PORT kornyezeti valtozoval (pl. 47124).
param([Parameter(ValueFromRemainingArguments = $true)][string[]]$CmdParts)
$port = 47123
if ($env:FREECODE_INPUT_PORT) { $port = [int]$env:FREECODE_INPUT_PORT }
$cmd = ($CmdParts -join ' ')
$c = New-Object System.Net.Sockets.TcpClient
$c.Connect('127.0.0.1', $port)
$s = $c.GetStream()
$w = New-Object System.IO.StreamWriter($s, (New-Object System.Text.UTF8Encoding($false)))
$w.AutoFlush = $true
$r = New-Object System.IO.StreamReader($s, [System.Text.Encoding]::UTF8)
$w.WriteLine($cmd)
$resp = $r.ReadLine()
$c.Close()
Write-Output $resp
