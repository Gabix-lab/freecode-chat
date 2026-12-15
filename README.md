# Freecode Chat – telefonos kliens a saját Freecode-odhoz

Ez az Android-alkalmazás a **számítógépeden futó** Freecode (OpenCode)
szolgáltatáshoz kapcsolódik a helyi hálózaton (Wi-Fi). A telefonon ugyanazokat a
beszélgetéseket látod, mint a gépen, és ugyanabba a chatbe tudsz írni – a válasz
élőben jelenik meg, az eszközhívásokkal együtt. A beszélgetéseket a
telefonról is átnevezheted, és az új chat munkamappáját kézzel is megadhatod.

> **Első alkalommal ezt olvasd el:** [Használati útmutató](HASZNALAT.md) –
> végigvezet a gépen és a telefonon is, lépésről lépésre.

![Első lépések](artifacts/onboarding-1.png "width=270")
![Cím és kód](artifacts/onboarding-2.png "width=270")
![Beszélgetések](artifacts/sessions.png "width=270")

## Letöltés

A kész APK a **Releases** oldalon van:
<https://github.com/Gabix-lab/freecode-chat/releases/latest>

1. Töltsd le az **app-release.apk** fájlt a telefonra.
2. Nyisd meg; az Android engedélyezze az ismeretlen forrásból telepítést
   (Beállítások → Alkalmazások → Speciális hozzáférés).
3. Indítsd el az appot. Az első képernyő három lépésben elmondja, mit kell
   tenni; utána csak a gép címe és a párosító kód kell.

A telefonon a *Freecode Chat* néven találod. Frissítéskor ugyanezt az APK-t
telepítsd – az adatok (cím, token, beállítások) megmaradnak.

## Első használat

Az app első indításakor magától végigvezet. Nem kell semmit kitalálni:

1. **A gépen** nyisd meg a Freecode mappát, és kattints duplán az
   `Inditas.bat` fájlra. Megnyílik egy fekete ablak.
2. **Abban az ablakban** van a `Szerver címe` és a `Párosító kód`
   (a kód 5 percig érvényes).
3. **A telefonon** írd be ezt a kettőt, majd nyomd meg a
   **Kapcsolódás** gombot. Ha a címet a gépről másoltad ki, elég a
   **Beillesztés a vágólapról** gomb.

Siker után megjelennek a beszélgetések. A kapcsolat később a jobb felső
**címkére** koppintva módosítható. A kapcsolat törlése után a cím megmarad a
mezőben, csak a kódot kell újra beírni.

## 0. Indítás egy kattintással

A mappában lévő **`Inditas.bat`** fájlra duplán kattintva minden elindul: a
szerver és az ngrok alagút is. Kiírja a címet és egy párosító kódot.

- **`Leallitas.bat`** – leállítja az alagutat és a szervert.

Ha az alagút már fut, az `Inditas.bat` nem indítja újra, csak kiír egy friss
kódot – így a telefon kapcsolata nem szakad meg.

## 1. Szerver indítása a számítógépen

PowerShellben, ebben a mappában:

```powershell
powershell -ExecutionPolicy Bypass -File tools\freecode-lan.ps1
```

A szkript elindítja a szervert a helyi hálózaton, és kiírja:

```
  Szerver címe:  192.168.0.214:4096
  Párosító kód:  mG3wX2KucgvqdWArLXE-Ig
```

- **Szerver címe** → a telefonon a „Szerver címe” mező.
- **Párosító kód** → a „Párosító kód” mező. 5 percig él, egyszer használható.

További kapcsolók:

| Kapcsoló | Mit tesz |
| --- | --- |
| `-OnlyCode` | Csak új párosító kódot kér a már futó szervertől |
| `-Stop` | Leállítja a szervert |
| `-AddFirewall` | Tűzfalszabály hozzáadása a helyi hálózathoz (egyszeri UAC-kérés) |
| `-Port 5000` | Más port használata |

A jelszó a `%LOCALAPPDATA%\FreecodeLan\password.txt` fájlban marad, így a
szerver újraindítása után a telefon kapcsolata **nem** szakad meg.

## 2. Telefon

Kész APK: a [Releases](https://github.com/Gabix-lab/freecode-chat/releases/latest)
oldalon. Fejlesztés közben a debug változat itt van:
`app\build\outputs\apk\debug\app-debug.apk`.

Telepítés USB-n:

```powershell
adb install -r app\build\outputs\apk\debug\app-debug.apk
```

Vagy másold át a telefonra, és nyisd meg. Utána az app magától végigvezet az
első használaton (lásd feljebb).

A telefon és a gép ugyanazon a Wi-Fi-hálózaton legyen – vagy használd az
ngrok-os állandó címet, ami mobilnetről is működik.


## 3. Távoli elérés mobilnetről

Nem kell router-portot nyitni: a gép kifelé kapcsolódik egy alagúthoz, és a
telefon a kapott címen éri el. A gépnek persze be kell lennie kapcsolva.

### ngrok – állandó cím (ingyenes)

Fix, saját HTTPS-címet ad. Egyszeri beállítás:

1. Regisztrálj: <https://dashboard.ngrok.com/signup> (ingyenes, nem kell
   bankkártya).
2. Futtasd: `powershell -ExecutionPolicy Bypass -File tools\freecode-ngrok.ps1`
   – a token beállítása után kiírja a címet.
3. Az authtoken itt van: <https://dashboard.ngrok.com/get-started/your-authtoken>

Ha a dashboardon van saját állandó címed (`valami.ngrok-free.app`), add meg
egyszer, hogy az legyen használva – így a cím nem változik:

```powershell
powershell -ExecutionPolicy Bypass -File tools\freecode-ngrok.ps1 -Domain valami.ngrok-free.app
```

A cím a `%LOCALAPPDATA%\FreecodeLan\ngrok-domain.txt` fájlba kerül, onnantól
minden indításnál azt használja. A címed itt találod:
<https://dashboard.ngrok.com/domains>

Jelenlegi beállítás: `submarine-viscosity-chirping.ngrok-free.dev` – ez már el
van mentve, elég simán indítani a szkriptet.

Ha nincs saját cím megadva, az ngrok IP-alapú címet ad, ami a nyilvános IP
változásakor megváltozhat.

> Az ingyenes csomag havi 1 GB forgalmat és 20 ezer kérést enged – ez erre
> bőven elég. Leállítás: `.\tools\freecode-ngrok.ps1 -Stop`

### Cloudflare – titkosított, de változó cím

```powershell
powershell -ExecutionPolicy Bypass -File tools\freecode-remote.ps1
```

Valódi HTTPS-címet ad (`https://valami.trycloudflare.com`), viszont minden
indításnál új. Ilyenkor a telefonon elég a **címet** átírni a Kapcsolat
képernyőn – a kód mezőt hagyd üresen, a párosítás megmarad.

### OpenVPN – saját VPN a géphez (LAN, opcionális)

Ha a telefon ugyanazon a Wi-Fi-n van, mint a gép, nem kell semmilyen alagút:
a gép saját OpenVPN szervere és a telefon VPN-kliense összeköti őket. A gép
lesz a `10.8.0.1`, a telefon a `10.8.0.2`.

1. A gépen (egyszer, rendszergazdai jogot kér):
   ```powershell
   powershell -ExecutionPolicy Bypass -File tools\openvpn\setup-server.ps1
   ```
   Ez OpenVPN-t feltételez (`winget install OpenVPNTechnologies.OpenVPN`),
   legenerálja a tanúsítványokat a `C:\ProgramData\FreecodeVpn` mappába,
   beállítja a szervert (UDP 1194, `10.8.0.0/24`) és a tűzfalszabályokat.
2. Telefonos profil készítése:
   ```powershell
   powershell -ExecutionPolicy Bypass -File tools\openvpn\make-phone-profile.ps1 -Remote 192.168.0.214
   ```
   (A `-Remote` a gép LAN-címe legyen; mobilnetről a router nyilvános címe,
   amihez a routeren UDP 1194-es portnyitás kell.) A `.ovpn` fájlt másold a
   telefonra, és importáld az **OpenVPN for Android** appban.
3. Az `Inditas.bat` után a szerver a `0.0.0.0:4096`-on hallgat, így a VPN-ről
   a `10.8.0.1:4096` címen érhető el. A telefonon a Freecode Chat
   **Kapcsolat** képernyőjén írd be a címet: `10.8.0.1:4096` (a kód mező
   maradhat üresen, a párosítás megmarad).

A `10.8.0.1:4096` cím csak akkor működik, ha a telefon VPN-je be van
kapcsolva. Mobilnetről való VPN-eléréshez a routeren UDP 1194-es portot kell
nyitni a gépre – ehhez router-admin belépés szükséges.

## Amit tud

- **Vezetett első beállítás:** három egyszerű lépés, utána kész. Ha a cím a
  gépről a vágólapra kerül, a **Beillesztés** gomb kiemeli belőle a címet és a
  kódot is – nem kell gépelni.
- Ha a gép nem érhető el, a lista megmondja, mit kell tenni (nem azt hazudja,
  hogy nincs beszélgetés).
- A gépen futó összes beszélgetés listája (futó beszélgetés jelölése
  „Fut” jelvénnyel).
- **Mappánkénti csoportosítás, mint a gépen:** a beszélgetések a gépük
  (projektmappájuk) szerint vannak rendezve. A fejlécen a mappa neve és útja,
  valamint a beszélgetések száma látszik; koppintással összecsukható, és
  görgetésnél a fejléc felül marad. A csoportok a legfrissebb beszélgetés
  szerint követik egymást.
- **Közös beszélgetéslista:** a telefon ugyanazt az adatbázist használja, mint
  a gépen futó Freecode, ezért a telefonon indított beszélgetés a gépen is
  megjelenik, és a gépen indított chat a telefonon is látszik. Az új chat a
  legutóbbi beszélgetés ügynök- és modellbeállítását kapja, hogy a gép ugyanúgy
  tudja folytatni.
- **Kis mobiladat:** a chat megnyitásakor csak a legutóbbi üzenetek jönnek át,
  a válasz közben pedig csak a legfrissebb pár üzenet frissül – egy teljes
  válasz így néhány KB, nem több MB. A régebbi üzeneteket a lista tetején
  lévő **Korábbi üzenetek** gombbal lehet betölteni, amikor kellenek.
- **A már betöltött beszélgetések megmaradnak:** a telefon elmenti őket, így
  újranyitáskor azonnal ott a tartalom (akár internet nélkül is), és csak a
  legutóbbi üzeneteket kérdezi le újra – nem tölti le az egészet.
- Élő kapcsolat csak akkor fut, amíg a chat a képernyőn van; háttérben nem
  fogy az adat.
- Keresés a beszélgetések között (cím vagy mappa szerint).
- Beszélgetés megnyitása, olvasása – markdown, kódbblokkok, eszközhívások.
- Írás bármelyik beszélgetésbe; a válasz élőben jön (SSE események), futás
  közben is lehet új üzenetet küldeni (sorba áll).
- „Leállítás” gomb a futó válasz megszakításához.
- Küldés után a chat alján **Gondolkodik…** buborék jelzi, hogy a Freecode
  dolgozik; a válasz megérkezésekor magától eltűnik.
- Válasz másolása: a válasz alatti **Másolás** gombbal vagy hosszú nyomással.
- Ugrás az utolsó üzenetre, ha feljebb görgettél (lefelé nyíl gomb).
- **Választás a telefonról:** ha a Freecode kérdést tesz fel (pl. melyik
  lehetőséget válaszd), a chat alján megjelenik a választópanel. Egy- és
  többválasztós kérdés, igen/nem, szám és szöveges mező is kitölthető; a
  **Mégsem** törli a kérdést.
- **Engedélykérés a telefonról:** parancs vagy fájlművelet előtt **Egyszer**,
  **Mindig** vagy **Elutasítás** gombbal dönthetsz. A panel a billentyűzet
  fölött is látható marad.
- **Parancsok futtatása kérdés nélkül:** a Kapcsolat képernyőn lévő kapcsolóval
  (alapból be) a megnyitott beszélgetéshez „mindent enged” szabály kerül, így a
  Freecode a parancsokat és fájlműveleteket magától futtatja. A szabály a
  beszélgetéshez tartozik, tehát a gépen is érvényes. Kikapcsolva a telefonon
  megnyitott beszélgetéseknél újra kérdez.
- **Új beszélgetés a projektmappában:** új chat indításakor mappát választasz a
  legutóbbi beszélgetések mappái közül (első alkalommal, illetve az „Új
  beszélgetés” gomb hosszú nyomásával bármikor). Így a gép ugyanabban a
  projektben látja a beszélgetést. A választás megjegyződik.
- **Beszélgetés törlése:** kuka ikon a chat fejlécében, vagy hosszú nyomás a
  listában. Megerősítés után a beszélgetés a gépről is törlődik (nem
  visszavonható).

## Amit nem tud (szándékosan)

- Képet/fájlt nem lehet küldeni a telefonról.
- Nincs háttér-értesítés, ha a válasz akkor érkezik, amikor az app zárva van.
- A beszélgetések és fájlok a gépen maradnak; a telefon csak kliens.

## Hogyan működik

```
Telefon (Android)  ⇄  Wi-Fi  ⇄  opencode serve (0.0.0.0:4096)  ⇄  a géped adatai
```

- A szerver `opencode serve --hostname 0.0.0.0 --port 4096`, jelszóval védve
  (`OPENCODE_SERVER_PASSWORD`).
- A párosító kódot a `/api/pair` adja, beváltása (`/auth/connect/<kód>`) egy
  hosszú élettartamú tokent ad a telefonnak; a jelszó nem kerül a telefonra.
- A telefon ezután `Basic opencode:<token>` fejléccel hívja az API-t, és a
  `/api/event` eseménysávot figyeli az élő frissítéshez. Az eseménysáv csak a
  szükséges típusokat kéri (`?types=…`), a szöveg- és gondolatfolyamok nélkül.
- Adatkímélés: a chat csak a legutóbbi 16 üzenetet tölti le, frissítéskor
  pedig 2-t; a lista 25 beszélgetést kér. A `Conn` egyetlen API-példányt
  használ, így a HTTPS-kapcsolat újra felhasználható.

## Fejlesztés

```powershell
.\gradlew.bat assembleDebug     # fejlesztői APK
.\gradlew.bat assembleRelease   # kiadási APK (aláírva)
.\gradlew.bat testDebugUnitTest # tesztek (nem kell hozzá telefon)
```

A tesztek Robolectric-kel futnak, így a kapcsolódás képernyője eszköz nélkül
is ellenőrizhető. A bemutató képek újrarajzolása:

```powershell
$env:FREECODE_SHOTS = "1"
.\gradlew.bat testDebugUnitTest --tests "*ScreenshotTest" --rerun
```

Kotlin + Material 3, `minSdk 26`. Az API-kliens: `FreecodeApi.kt`, az
üzenetfeldolgozás: `SessionParser.kt`, a markdown: `Markdown.kt`.

A kiadási APK aláírásához a projekt gyökerében egy `keystore.properties` kell
(nincs a repóban, és nem is kerülhet fel):

```properties
storeFile=C:\\Users\\…\\freecode-release.jks
storePassword=…
keyAlias=freecode
keyPassword=…
```

A kulcs nélkül az `assembleRelease` aláíratlan APK-t ad, a debug build viszont
mindig működik. A kulcsot és a jelszót őrizd meg: a későbbi frissítéseket is
ezzel kell aláírni, különben az Android nem engedi a frissítést a régi appra.

