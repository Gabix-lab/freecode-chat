# Használati útmutató

Ez a leírás végigvezet az egész beállításon: a gépen és a telefonon is.
Nem kell hozzá programozni. Az első beállítás egyszeri, utána mindennap
elég két kattintás.

> **Röviden:** a gépen duplán kattintasz az `Inditas.bat`-ra, a telefonon
> megnyitod az appot, és beírod a fekete ablakban látott két adatot. Kész.

---

## 1. Mire van szükség

| Kell | Miért |
| --- | --- |
| Windows-os számítógép | Ezen fut a Freecode, itt vannak a fájljaid |
| Androidos telefon (8.0 vagy újabb) | Ezen lesz az app |
| Internet a gépen | Az ngrok alagút ezen keresztül éri el a gépet |
| Freecode telepítve a gépre | Ez az a program, amivel a telefon beszélget |

A telefon és a gép **nem kell, hogy ugyanazon a Wi-Fi-n legyen** – az
alagút miatt mobilnetről is működik.

---

## 2. A gép beállítása (egyszer kell)

### 2.1. Freecode a gépen

A telefonnak nincs saját „agy”: az app csak ablakot ad a gépen futó
Freecode-hoz. Ezért a gépen telepítve kell lennie a Freecode-nak
(`opencode` parancs).

Ellenőrzés: nyomj `Win + R`-t, írd be, hogy `powershell`, majd ezt:

```powershell
opencode --version
```

Ha kiír egy verziószámot, jó. Ha „nem található” hibát ír, előbb a
Freecode-ot kell telepíteni a gépre.

### 2.2. Ennek a mappának a letöltése

1. Nyisd meg: <https://github.com/Gabix-lab/freecode-chat>
2. Zöld **Code** gomb → **Download ZIP**.
3. Csomagold ki egy egyszerű helyre, például `C:\FreecodeChat`.
   *Ne* a `Program Files` alá, mert ott nem tud írni a program.

Ha inkább git-tel dolgozol:

```powershell
git clone https://github.com/Gabix-lab/freecode-chat.git C:\FreecodeChat
```

### 2.3. Első indítás

Kattints duplán az **`Inditas.bat`** fájlra. Megnyílik egy fekete ablak.

Első alkalommal ez történik:

1. **ngrok letöltése** – egyszeri, kb. 33 MB. Kicsit várni kell.
2. **ngrok fiók** – ha még nincs, az ablak elkéri az ingyenes
   **authtoken**-t. Ezt egyszer kell megadni:
   - Regisztráció (ingyenes, nem kell bankkártya):
     <https://dashboard.ngrok.com/signup>
   - Token másolása:
     <https://dashboard.ngrok.com/get-started/your-authtoken>
   - Illeszd be az ablakba (jobb klikk a fekete ablakban = beillesztés).
     Gépelés közben nem látszik semmi – ez normális.
3. **Szerver indítása** – elindul a Freecode és az alagút.

A végén valami ilyesmit ír:

```
  Freecode Chat  ·  ngrok (állandó cím)
  -----------------------------------------

  Szerver címe:  submarine-viscosity-chirping.ngrok-free.dev
  Párosító kód:  mG3wX2KucgvqdWArLXE-Ig

  Ez a cím állandó, mobilnetről is elérhető, HTTPS-en.
  A kód 5 percig érvényes.
```

Ez a két adat kell a telefonhoz. **A kód 5 percig él**, a cím viszont
állandó. Ha lejár a kód, indítsd újra az `Inditas.bat`-ot – a cím ugyanaz
marad, csak új kódot ad.

> Az ablakot **ne zárd be**, amíg használni akarod a telefont. Ha bezárod,
> megszakad a kapcsolat.

### 2.4. Állandó cím beállítása (egyszer, ajánlott)

Ha az ngrok fiókodnak van saját címe, egyszer megadhatod, hogy az legyen
használva – így a cím soha nem változik:

1. A címed itt találod: <https://dashboard.ngrok.com/domains>
2. PowerShellben, a mappában:

```powershell
powershell -ExecutionPolicy Bypass -File tools\freecode-ngrok.ps1 -Domain sajat-nev.ngrok-free.app
```

A cím elmentődik, onnantól mindig ezt használja. Ezt a lépést csak egyszer
kell megtenni.

---

## 3. A telefon beállítása

### 3.1. Az app telepítése

1. A telefonon nyisd meg:
   <https://github.com/Gabix-lab/freecode-chat/releases/latest>
2. Töltsd le a **FreecodeChat-….apk** fájlt.
3. Nyisd meg a letöltött fájlt. Az Android kérni fogja, hogy engedélyezd a
   telepítést az adott alkalmazásból (böngésző vagy fájlkezelő) –
   engedélyezd, majd lépj vissza és telepítsd.

**Xiaomi / Redmi telefonon** két dolgot kell még engedélyezni, különben nem
indul el a telepítés:

- Beállítások → Jelszavak és biztonság → Adatvédelem →
  **Ismeretlen források telepítése** → a böngésző engedélyezése.
- Ha „Blokkolt” üzenetet ír: kapcsold ki a **MIUI optimalizációt**
  (Fejlesztői beállítások), vagy telepíts a Fájlkezelőből.

A telepítés után **Freecode Chat** néven találod a menüben.

### 3.2. Első indítás

Az app magától végigvezet három lépésen:

1. **Első lépések** – elmondja, mit kell a gépen megtenni. Nyomd meg a
   **Tovább** gombot.
2. **Cím és kód** – ide kerül a fekete ablakban látott két adat.
   - **A gép címe**: pl. `submarine-viscosity-chirping.ngrok-free.dev`
     (a `https://` nem kell, az app magától hozzáteszi)
   - **Párosító kód**: a hosszú betű-szám sor
   - Ha a gépen kimásoltad az egészet, elég a **Beillesztés a vágólapról**
     gomb – kiemeli belőle a címet és a kódot is.
3. **Sikerült!** – kész, az app továbblép a beszélgetésekhez.

Ha a kód lejárt, ezt írja: *„Érvénytelen vagy lejárt kód”*. Ilyenkor a gépen
indítsd újra az `Inditas.bat`-ot, és írd be az új kódot.

### 3.3. Későbbi beállítások

A beszélgetések listájának jobb felső sarkában a **címkére** koppintva
nyílik a Kapcsolat képernyő. Itt tudod:

- átírni a címet (ha mondjuk másik gépre váltasz),
- újra beírni a kódot,
- kikapcsolni a **Parancsok futtatása kérdés nélkül** opciót,
- törölni a kapcsolatot (**Kapcsolat törlése**).

A cím a kapcsolat törlése után is megmarad a mezőben – csak a kódot kell
újra beírni.

### 3.4. OpenVPN (opcionális, otthoni Wi-Fi-n)

Ha a telefon és a gép ugyanazon a Wi-Fi-n van, a Freecode Chat a VPN-en
keresztül is eléri a gépet – ilyenkor nem kell ngrok.

A gépen (egyszer, rendszergazdai engedélyt kér):

```powershell
powershell -ExecutionPolicy Bypass -File tools\openvpn\setup-server.ps1
powershell -ExecutionPolicy Bypass -File tools\openvpn\make-phone-profile.ps1 -Remote 192.168.0.214
```

- A második parancsban a `-Remote` a gép LAN-címe (a routerben látszik,
  például `192.168.0.214`).
- A kész `C:\ProgramData\FreecodeVpn\phone.ovpn` fájlt vidd át a telefonra
  (USB-vel vagy fájlmegosztással), majd az **OpenVPN for Android** appban
  importáld (`+` → Import profile).
- Indítsd el a gépen az `Inditas.bat`-ot, a telefonon kapcsold be a VPN-t,
  és a Freecode Chat **Kapcsolat** képernyőjén írd be a címet:
  **`10.8.0.1:4096`**. A kód mezőt hagyd üresen – a párosítás megmarad.
- Az app addig éri el így a gépet, amíg a telefon VPN-je be van kapcsolva.
  Ha kikapcsolod, írd vissza az ngrok-os címet.

Mobilnetről a saját VPN csak akkor működik, ha a routeren UDP 1194-es port
van nyitva a gépre (ehhez router-admin belépés kell); ilyenkor a telefonos
profilban a `-Remote` helyére a router nyilvános címe kerül.

---

## 4. Mindennapi használat

### Indítás

1. A gépen: dupla kattintás az **`Inditas.bat`**-ra.
2. A telefonon: **Freecode Chat** megnyitása.

Ha a telefon már párosítva van, a kódot nem is kell beírni – elég, ha a
fekete ablak fut. (Ha a cím változott, azt kell átírni.)

### Leállítás

A gépen: dupla kattintás a **`Leallitas.bat`**-ra. Ez leállítja az alagutat
és a szervert is. Utána a telefonnak nincs kapcsolata, amíg újra nem
indítod.

### A fontosabb gombok

| Hol | Mit tesz |
| --- | --- |
| **Új beszélgetés** (lent) | Új chat indítása a legutóbbi mappában. **Hosszú nyomással** megadhatod a mappát kézzel is (a teljes útvonalat, például `C:\Users\Nev\Documents\projekt`), vagy választhatsz a legutóbbiak közül. |
| **Korábbi üzenetek** (a chat tetején) | Régi üzenetek betöltése. Csak akkor jönnek át, ha kéred – így nem fogy a mobiladat. |
| **Leállítás** | Megszakítja a futó választ. |
| **Ceruza ikon** (a chat fejlécében) | Beszélgetés átnevezése. A cím a gépen is megváltozik. |
| **Kuka ikon** (a chat fejlécében) | Beszélgetés törlése. A gépről is törlődik, és nem vonható vissza. |
| Hosszú nyomás egy beszélgetésen (listában) | Menü: **Átnevezés** vagy **Törlés**. |
| **Mappafejléc** (listában) | A beszélgetések mappánként vannak csoportosítva, ahogy a gépen. A fejlécen látszik a mappa neve és útja, mellette a benne lévő beszélgetések száma. Koppintással össze- és kicsukható; görgetésnél felül marad. |
| **Másolás** (válasz alatt) | A válasz a vágólapra kerül. |

### Gondolkodik…

Küldés után a chat alján **Gondolkodik…** buborék jelenik meg pattogó
pontokkal. Ez azt jelenti, hogy a Freecode dolgozik. Amikor megjön a válasz,
magától eltűnik.

### Kérdések és engedélykérések

Ha a Freecode kérdez („melyiket szeretnéd?”), a chat alján panel jelenik
meg. Ugyanígy, ha engedélyt kér egy parancs futtatásához: **Egyszer**,
**Mindig** vagy **Elutasítás**.

Ha nem akarsz minden parancsnál külön engedélyt adni, kapcsold be a
**Parancsok futtatása kérdés nélkül** opciót a Kapcsolat képernyőn. Ez a
beállítás a beszélgetéshez tartozik, tehát a gépen is érvényes.

> Ez azt jelenti, hogy a Freecode a gépeden engedélykérés nélkül futtathat
> parancsokat és módosíthat fájlokat. Csak akkor hagyd bekapcsolva, ha
> megbízol a feladatokban, amiket adsz neki.

### Mennyi adatot használ?

Nagyon keveset. A chat megnyitásakor csak a legutóbbi üzenetek jönnek át, a
válasz közben pedig csak a legfrissebb részletek. Egy teljes válasz
néhány KB – nem MB. A régi üzeneteket külön gombbal lehet betölteni.
Háttérben az app egyáltalán nem forgalmaz.

### A már megnyitott beszélgetések megmaradnak

Amit egyszer megnyitottál, azt a telefon elmenti. Ha visszatérsz a
beszélgetésbe, azonnal ott a tartalom – akkor is, ha éppen nincs internet
(vagy nem fut a gép) –, és csak a legutóbbi üzeneteket kérdezi le újra,
hogy a gép esetleges új válaszai is bekerüljenek. Így nem kell ugyanazt
újra letölteni, és nem tűnik el a már betöltött rész.

Ez a mentés a telefon belső gyorsítótárában van, és a beszélgetés
törlésekor (vagy a **Kapcsolat törlése** gombbal) magától törlődik.
Ha minden mentett tartalmat törölni szeretnél, a telefon Beállítások →
Alkalmazások → Freecode Chat → **Tárhely** → **Gyorsítótár törlése**
menüjében teheted meg.

---

## 5. Ha valami nem működik

| Amit lát | Mit jelent | Mit tegyél |
| --- | --- | --- |
| „Nem érhető el a gép ezen a címen” | A fekete ablak nincs nyitva, vagy lejárt az alagút | Indítsd újra az `Inditas.bat`-ot a gépen |
| „Érvénytelen vagy lejárt kód” | Az 5 perc letelt | Indítsd újra az `Inditas.bat`-ot, és írd be az új kódot |
| „Az 'opencode' parancs nem található” (a fekete ablakban) | A gépen nincs Freecode telepítve | Telepítsd a Freecode-ot, vagy futtasd ott, ahol elérhető |
| A lista üres, és azt írja: „Nem érhető el a gép” | Nincs kapcsolat | Ellenőrizd a fekete ablakot és a címet a Kapcsolat képernyőn |
| Az ngrok azt írja, hogy a cím foglalt / nem használható | A megadott cím nem ehhez a fiókhoz tartozik | Hagyd üresen a `-Domain`-t, az ngrok ad helyette címet |
| A telefon nem engedi telepíteni az APK-t | Ismeretlen forrás tiltva | Lásd a 3.1. pont Xiaomi bekezdését |
| Az app „Kapcsolat törlése” után nem lép be | Nincs token | Írd be újra a címet és a friss kódot |
| Minden lassú / nem jön válasz | A gép elaludt vagy bezártad az ablakot | Ébresszted a gépet, indítsd újra az `Inditas.bat`-ot |
| A `10.8.0.1:4096` cím nem érhető el | A telefon VPN-je nincs bekapcsolva, vagy nem ugyanazon a Wi-Fi-n van | Kapcsold be az OpenVPN-t, vagy írd vissza az ngrok-os címet |

Ha az ngrok token hibás, ezt írja ki a fekete ablak. Ilyenkor újra be kell
állítani:

```powershell
& "$env:LOCALAPPDATA\FreecodeLan\bin\ngrok.exe" config add-authtoken ÚJ_TOKEN
```

---

## 6. Amit érdemes megjegyezni

- **A beszélgetések a gépen vannak.** A telefon csak megjeleníti és vezérli
  őket. Ha a telefonról törölsz egy beszélgetést, az a gépen is törlődik.
- **Közös a lista.** A telefon ugyanazt az adatbázist használja, amit a gépen
  futó Freecode. Ezért amit a telefonon indítasz, az a gépen is megjelenik
  (a Freecode ablakában elég a beszélgetéslistát frissíteni vagy újranyitni),
  és fordítva: a gépen indított chat a telefonon is ott van.
- **A gépnek be kell lennie kapcsolva.** Ha a gép alszik, a telefon nem ér
  semmit el.
- **A jelszó és a token nem kerül a telefonra.** A telefon egy külön tokent
  kap, amit bármikor vissza lehet vonni a kapcsolat törlésével.
- **Az ingyenes ngrok** havi 1 GB forgalmat és 20 ezer kérést enged. Ez a
  használat mellett bőven elég – a fenti adatkímélés miatt egy nap többnyire
  pár száz KB.

### Fájlok, amiket ne törölj

| Hely | Mi van benne |
| --- | --- |
| `%LOCALAPPDATA%\FreecodeLan\password.txt` | A szerver jelszava. Ha törlöd, a telefon újra párosítani kell. |
| `%LOCALAPPDATA%\FreecodeLan\ngrok-domain.txt` | Az állandó cím. |
| `%LOCALAPPDATA%\FreecodeLan\release-keystore-info.txt` | Az APK aláírókulcsának jelszava. Csak akkor kell, ha új verziót készítesz. |
| `%LOCALAPPDATA%\ngrok\ngrok.yml` | Az ngrok token. |

Ezek a fájlok a gépen maradnak, nem kerülnek fel a netre.

---

## 7. Egy perces kivonat

```
GÉP:      Inditas.bat  →  fekete ablak  →  ott a cím + kód
TELEFON:  app  →  Tovább  →  cím + kód  →  Kapcsolódás
HASZNÁLAT: írj a chatbe, a válasz élőben jön
VÉGE:     Leallitas.bat
```

Ha elakadsz, a leggyakoribb ok a lejárt kód vagy a bezárt fekete ablak –
mindkettőt az `Inditas.bat` újraindítása oldja meg.
