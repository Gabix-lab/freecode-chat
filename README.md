# Freecode Chat – telefonos kliens a saját Freecode-odhoz

Ez az Android-alkalmazás a **számítógépeden futó** Freecode (OpenCode)
szolgáltatáshoz kapcsolódik **Tailscale**-en keresztül: otthoni Wi-Fi-n és
mobilnetről is működik. A telefonon ugyanazokat a beszélgetéseket látod, mint a
gépen, és ugyanabba a chatbe tudsz írni – a válasz élőben jelenik meg, az
eszközhívásokkal együtt. A beszélgetéseket a telefonról is átnevezheted, és az
új chat munkamappáját kézzel is megadhatod.

> **2.0 – teljes Rust átírás:** az app natív felülete (eframe/egui) és a gépi
> indító is Rustban készült; a régi Kotlin app már nincs a buildben. A telefonos
> app gyorsabb, kisebb adatforgalmú, és ugyanazokat a funkciókat tudja.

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
szerver a gépen (a Tailscale-en és a helyi hálózaton is elérhetően). Kiírja a
címet és egy párosító kódot.

- **`Leallitas.bat`** – leállítja a szervert. A Tailscale bekapcsolva maradhat.

A gépen a **Tailscale** szolgáltatás automatikusan indul, és a telefonnal
ugyanabba a fiókba van bejelentkezve. Ha a szerver már fut, az `Inditas.bat`
nem indítja újra, csak kiír egy friss kódot – így a telefon kapcsolata nem
szakad meg.

## 1. Szerver indítása a számítógépen

A gépindító egy önálló Rust program (`tools\freecode-launcher.exe`). Ugyanaz,
mint az `Inditas.bat` – parancssorból így hívható:

```powershell
tools\freecode-launcher.exe
```

A program elindítja a szervert, és kiírja:

```
  Szerver címe:  100.65.212.101:4096
  Párosító kód:  mG3wX2KucgvqdWArLXE-Ig
```

- **Szerver címe** → a telefonon a „Szerver címe” mező.
- **Párosító kód** → a „Párosító kód” mező. 5 percig él, egyszer használható.

További kapcsolók:

| Kapcsoló | Mit tesz |
| --- | --- |
| `--only-code` | Csak új párosító kódot kér a már futó szervertől |
| `--stop` | Leállítja a szervert |
| `--add-firewall` | Tűzfalszabály hozzáadása a helyi hálózathoz (egyszeri UAC-kérés) |
| `--port 5000` | Más port használata |
| `--directory C:\projekt` | A szerver munkamappája (alapból a felhasználói mappa) |

A kapcsolók a `.bat` fájloknak is átadhatók, például:
`Inditas.bat --only-code` vagy `Inditas.bat --add-firewall`.

A jelszó a `%LOCALAPPDATA%\FreecodeLan\password.txt` fájlban marad, így a
szerver újraindítása után a telefon kapcsolata **nem** szakad meg.

## 2. Telefon

Kész APK: a [Releases](https://github.com/Gabix-lab/freecode-chat/releases/latest)
oldalon. Fejlesztés közben az aláírt kiadási APK itt van:
`rust\android\build\outputs\apk\release\android-release.apk`.

Telepítés USB-n:

```powershell
adb install -r app\build\outputs\apk\debug\app-debug.apk
```

Vagy másold át a telefonra, és nyisd meg. Utána az app magától végigvezet az
első használaton (lásd feljebb).

A telefonon a **Tailscale** legyen bekapcsolva (a VPN ikon látszik az
állapotsorban), és ugyanabba a fiókba legyen bejelentkezve, mint a gép. A cím
`100.65.212.101:4096` – a telefon a saját Tailscale-hálózatán keresztül
otthoni Wi-Fi-n és mobilnetről is eléri a gépet.

## 3. Távoli elérés mobilnetről (Tailscale)

Nem kell router-portot nyitni és nem kell egyéb alagút: a gép és a telefon
a Tailscale saját, titkosított hálózatán keresztül beszél. A gépnek persze
bekapcsolva kell lennie.

1. A gépen a Tailscale telepítve van és fut (`Tailscale` szolgáltatás,
   automatikusan indul). A gép címe a Tailscale-hálózaton:
   `100.65.212.101` (`freecode-pc`).
2. A telefonon a Tailscale app be van jelentkezve ugyanabba a fiókba
   (`czinkoczkimarcian1@gmail.com`), a hálózat neve `redmi-9c`
   (`100.95.193.105`). Indítás után a **Connect** gombra koppintva kapcsolódik.
3. Az `Inditas.bat` után a szerver a `0.0.0.0:4096`-on hallgat, így a
   Tailscale-ről a `100.65.212.101:4096` címen érhető el. A telefonon a
   Freecode Chat **Kapcsolat** képernyőjén ez a cím van beállítva.

A cím mindig ugyanaz, akkor is, ha a gép nyilvános IP-je vagy a Wi-Fi
változik. Ha a telefonon a Tailscale „Not connected”, nyisd meg az appot és
koppints a **Connect** gombra – utána a Freecode Chat újra eléri a gépet.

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
  megjelenik, és a gépen indított chat a telefonon is látszik. Ha a gépi
  Freecode app fut, a gépindító a telefon kéréseit az ő motorjához továbbítja,
  és a gépi app oldalsávjának helyi indexét is naprakészen tartja: a telefonon
  létrehozott vagy átnevezett beszélgetés bekerül, a törölt pedig a motor
  adatbázisából és az indexből is eltűnik (nem marad fantom bejegyzés). A gépi
  app oldalsávja fókuszra (vagy újraindításra) frissül. Az új chat a legutóbbi
  beszélgetés ügynök- és modellbeállítását kapja, hogy a gép ugyanúgy tudja
  folytatni.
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
Telefon (Android)  ⇄  Tailscale  ⇄  opencode serve (0.0.0.0:4096)  ⇄  a géped adatai
```

- Ha a gépi Freecode app fut (van asztali motor a `service.json` szerint), az
  `Inditas.bat` nem indít külön szervert, hanem egy TCP-továbbítót tesz a
  `0.0.0.0:4096` portra, amely a gépi app motorjához (`127.0.0.1:49580`)
  továbbít. Így a telefon ugyanazzal a szerverrel beszél, mint a gépi app, a
  párosító kód pedig a gépi motor címére szól. Egy háttérszál másfél
  másodpercenként a motor beszélgetéslistájából frissíti a gépi app helyi
  indexfájljait (`~/.freecode/native/desktop/recent-projects/...`): új chat,
  átnevezés, utolsó aktivitás, új mappa esetén új projekt, és a motorban már
  nem létező (törölt) bejegyzések kiszűrése.
- Ha nincs asztali motor, a gépindító a régiek szerint önálló
  `opencode serve --hostname 0.0.0.0 --port 4096` szervert indít, jelszóval
  védve (`OPENCODE_SERVER_PASSWORD`), a közös adatbázissal.
- A párosító kódot a `/api/pair` adja, beváltása (`/auth/connect/<kód>`) egy
  hosszú élettartamú tokent ad a telefonnak; a jelszó nem kerül a telefonra.
- A telefon ezután `Basic opencode:<token>` fejléccel hívja az API-t, és a
  `/api/event` eseménysávot figyeli az élő frissítéshez. Az eseménysáv csak a
  szükséges típusokat kéri (`?types=…`), a szöveg- és gondolatfolyamok nélkül.
- Adatkímélés: a chat csak a legutóbbi 16 üzenetet tölti le, frissítéskor
  pedig 2-t; a lista 25 beszélgetést kér. A `Conn` egyetlen API-példányt
  használ, így a HTTP-kapcsolat újra felhasználható, a megszakított kérések
  pedig azonnal leállnak.

## Fejlesztés

A 2.0-s verzió **teljes egészében Rustban** készült: az Android app natív
felülete (eframe/egui) a `rust/android` mappában, a közös logika és az API
(`rust/core`), a gépindító pedig a `rust/launcher`. A régi Kotlin változat
(`app/`) csak referenciaként maradt meg, a build nem használja.

```powershell
# a közös logika tesztjei (nem kell hozzá telefon)
cd rust
cargo test -p freecode-core

# a gépindító
cargo build -p freecode-launcher --release
copy target\release\freecode-launcher.exe ..\tools\freecode-launcher.exe

# az Android app natív könyvtárai + kiadási APK
$env:ANDROID_NDK_HOME = "C:\Users\User\AppData\Local\Android\Sdk\ndk\30.0.16248370"
$env:ANDROID_HOME = "C:\Users\User\AppData\Local\Android\Sdk"
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -P 26 -o android/src/main/jniLibs build --release
cd ..
.\gradlew.bat :android:assembleRelease
```

A natív felület, a szövegbevitel (IME) és az API-kód a `rust/android/src`
alatt van; a `minSdk 26`. A kiadási APK aláírásához a gyökérben lévő
`keystore.properties` fájlra van szükség (lásd lejjebb).

### Tesztelés érintés-injektálással (adb)

A telefon nem rootolt, a MIUI pedig letiltja az `adb shell input`-ot, ezért az
app saját maga is tud koppintást, hosszú nyomást, húzást és szövegbevitelt
fogadni egy **csak helyi** (`127.0.0.1`) TCP porton (`rust/android/src/testinput.rs`).
A port alapból `47123`; a `FREECODE_TEST_INPUT_PORT` környezeti változóval vagy
az `input_port` indító extrával átállítható. Eléréséhez a gépen:

```powershell
adb forward tcp:47123 tcp:47123
.\tools\erintes.ps1 info                      # nézet, aktív mező, állapot
.\tools\erintes.ps1 tap 360 690               # koppintás (screencap képpont)
.\tools\erintes.ps1 long 360 690 1100         # hosszú nyomás
.\tools\erintes.ps1 drag 360 1000 360 400 350 # húzás / görgetés
.\tools\erintes.ps1 text "Szia"               # beírás az aktív mezőbe
```

A felületi elemek a valódi `screencap` képen mért pontokkal címezhetők
(720×1600 képpont a 360×800-as képernyőn). A csatorna a hálózaton kívülről nem
érhető el, és csak akkor válaszol, ha az app fut.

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

