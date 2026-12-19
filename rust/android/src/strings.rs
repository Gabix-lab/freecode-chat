//! A felület magyar szövegei (a régi `strings.xml` készletből).

#![allow(dead_code)]

pub const APP_NAME: &str = "Freecode Chat";
pub const SESSIONS_TITLE: &str = "Beszélgetések";
pub const CHAT_HINT: &str = "Írj a Freecode-nak…";
pub const SEND: &str = "Küldés";
pub const STOP: &str = "Leállítás";
pub const NEW_CHAT: &str = "Új beszélgetés";
pub const REFRESH: &str = "Frissítés";
pub const SETTINGS: &str = "Kapcsolat";
pub const BACK: &str = "Vissza";
pub const WELCOME_TITLE: &str = "Első lépések";
pub const WELCOME_BODY: &str =
    "Ez az app a számítógépeden futó Freecode-hoz kapcsolódik. Csak három dolgot kell tenned, az egész egy perc.";
pub const STEP1_TITLE: &str = "Indítsd el a gépen a Freecode-ot";
pub const STEP1_BODY: &str =
    "Nyisd meg a Freecode mappát a gépen, és kattints duplán az „Inditas.bat” nevű fájlra. Megnyílik egy fekete ablak.";
pub const STEP2_TITLE: &str = "Olvasd le az ablakban a címet és a kódot";
pub const STEP2_BODY: &str =
    "A fekete ablakban két sor van: „Szerver címe” és „Párosító kód”. A kód 5 percig érvényes.";
pub const STEP3_TITLE: &str = "Írd be őket ide";
pub const STEP3_BODY: &str =
    "A következő képernyőn két mezőt töltesz ki. Utána a gépen lévő beszélgetéseid megjelennek a telefonon.";
pub const WELCOME_START: &str = "Tovább";
pub const WELCOME_NOTE: &str =
    "Ha a gépen még nincs Freecode, előbb azt kell beállítani. Az app egyedül nem tud beszélgetni.";
pub const FORM_TITLE: &str = "Cím és kód";
pub const FORM_BODY: &str =
    "Írd be a gépen látott két adatot. Ha a címet onnan másoltad ki, használd a „Beillesztés” gombot.";
pub const FIELD_HOST: &str = "A gép címe";
pub const FIELD_CODE: &str = "Párosító kód";
pub const HINT_HOST: &str = "A https:// nem kell. Pl. 100.65.212.101:4096";
pub const HINT_CODE: &str = "A gépen a kód mellett álló hosszú betű-szám sor.";
pub const PASTE_HOST: &str = "Beillesztés a vágólapról";
pub const PASTE_CODE: &str = "Kód beillesztése";
pub const PASTE_EMPTY: &str =
    "A vágólap üres. Másold ki a gépen a címet, majd próbáld újra.";
pub const PASTE_NO_HOST: &str =
    "A vágólapon nincs webcím. Másold ki a gépről a címet (pl. 100.65.212.101:4096).";
pub const PASTE_NO_CODE: &str = "A vágólapon nincs párosító kód. Másold ki a gépről a kódot.";
pub const CONNECT: &str = "Kapcsolódás";
pub const CONNECTING: &str = "Kapcsolódás a géphez…";
pub const DISCONNECT: &str = "Kapcsolat törlése";
pub const HELP_SHOW: &str = "Nem működik? Segítség";
pub const HELP_HIDE: &str = "Segítség elrejtése";
pub const HELP_BODY: &str = "• „Nem érhető el a gép”: a fekete ablak be van zárva, vagy nem ugyanaz a cím, ami ott áll.\n• „Érvénytelen vagy lejárt kód”: az 5 perc letelt. Indítsd újra az „Inditas.bat” fájlt a gépen, és írd be az új kódot.\n• Mobilnetről is működik, ha a gépen és a telefonon is fut a Tailscale, és a telefonon be van kapcsolva. A szervert a gépen az „Inditas.bat” indítja.";
pub const SUCCESS_TITLE: &str = "Sikerült!";
pub const SUCCESS_BODY: &str = "A telefon most már látja a géped beszélgetéseit.";
pub const SUCCESS_BUTTON: &str = "Beszélgetések megnyitása";
pub const ERR_HOST_MISSING: &str = "Írd be a gép címét.";
pub const ERR_CODE_MISSING: &str = "Írd be a párosító kódot.";
pub const ERR_BAD_CODE: &str =
    "Érvénytelen vagy lejárt kód. A gépen indítsd újra az „Inditas” fájlt, és írd be az új kódot.";
pub const ERR_UNREACHABLE: &str = "Nem érhető el a gép ezen a címen. Ellenőrizd, hogy fut a fekete ablak, és hogy jó címet írtál be.";
pub const GROUP_UNFILED: &str = "Mappa nélkül";
pub const EMPTY_SESSIONS: &str =
    "Még nincs beszélgetés. Indíts egyet az „Új beszélgetés” gombbal.";
pub const EMPTY_OFFLINE: &str =
    "Nem érhető el a gép. Indítsd el a gépen az „Inditas.bat” fájlt, és ellenőrizd a címet a Kapcsolat képernyőn.";
pub const SEARCH_SESSIONS: &str = "Beszélgetések keresése…";
pub const CLEAR_SEARCH: &str = "Keresés törlése";
pub const RUNNING_BADGE: &str = "Fut";
pub const OLDER_MESSAGES: &str = "Korábbi üzenetek";
pub const OLDER_LOADING: &str = "Betöltés…";
pub const AUTO_RUN_SHORT: &str = "Parancsok futtatása kérdés nélkül";
pub const AUTO_RUN_SHORT_NOTE: &str =
    "A Freecode a gépeden parancsokat futtathat. Ha be van kapcsolva, nem kérdez rá minden alkalommal.";
pub const CHOOSE_FOLDER: &str = "Melyik mappában dolgozzon?";
pub const DELETE_CHAT: &str = "Beszélgetés törlése";
pub const DELETE: &str = "Törlés";
pub const CANCEL: &str = "Mégsem";
pub const DELETE_FAILED: &str = "A törlés nem sikerült.";
pub const CHAT_DELETED: &str = "Beszélgetés törölve";
pub const RENAME_CHAT: &str = "Átnevezés";
pub const RENAME_FIELD: &str = "Beszélgetés címe";
pub const RENAME_NOTE: &str =
    "A cím a gépen is megváltozik, mert ugyanaz a beszélgetés.";
pub const RENAME_FAILED: &str = "Az átnevezés nem sikerült.";
pub const CHAT_RENAMED: &str = "Beszélgetés átnevezve";
pub const ERR_TITLE_MISSING: &str = "Írd be az új címet.";
pub const SAVE: &str = "Mentés";
pub const CREATE: &str = "Létrehozás";
pub const FOLDER_BODY: &str =
    "Add meg a gép egy mappájának teljes útvonalát. A Freecode ebben a mappában fog dolgozni, és a gép is ezt látja majd.";
pub const FOLDER_FIELD: &str = "Mappa útvonala";
pub const FOLDER_EXAMPLE: &str = "Például: C:\\Users\\Nev\\Documents\\projekt";
pub const FOLDER_RECENT: &str = "Legutóbbi mappák";
pub const ERR_FOLDER_MISSING: &str = "Írd be a mappa útvonalát.";
pub const ERR_FOLDER_INVALID: &str =
    "Ez nem tűnik teljes útvonalnak. Például: C:\\Users\\Nev\\Documents\\projekt";
pub const COPY_MESSAGE: &str = "Másolás";
pub const COPIED: &str = "Vágólapra másolva";
pub const JUMP_TO_LATEST: &str = "Ugrás a legutolsó üzenetre";
pub const CHAT_EMPTY_TITLE: &str = "Kezdd el a beszélgetést";
pub const CHAT_EMPTY_BODY: &str =
    "Írd be alább, mit csináljon a Freecode a gépeden. A válasz élőben jelenik meg.";
pub const EMPTY_CHAT: &str = "Írd be az első üzenetet.";
pub const CONN_ERROR: &str = "Nem sikerült kapcsolódni. Ellenőrizd a címet és a kódot.";
pub const SENDING_FAILED: &str = "Az üzenet küldése nem sikerült.";
pub const THINKING: &str = "Dolgozik…";
pub const THINKING_BUBBLE: &str = "Gondolkodik";
pub const SESSION_DELETED_NOTICE: &str = "Ezt a beszélgetést a gépen törölték.";
pub const SESSION_GONE_NOTICE: &str = "Ez a beszélgetés már nem létezik a gépen.";
pub const CREATE_FAILED: &str = "Nem sikerült létrehozni a beszélgetést.";
pub const FREECODE: &str = "Freecode";

pub fn older_tools(hidden: usize) -> String {
    format!("⋯ {hidden} korábbi eszközhívás")
}

// ---- kérdés- és engedélypanel
pub const PANEL_FORM_BADGE: &str = "Válasz szükséges";
pub const PANEL_PERMISSION_BADGE: &str = "Engedély szükséges";
pub const PANEL_DEFAULT_TITLE: &str = "Kérdés";
pub const PANEL_PERMISSION_SUBTITLE: &str =
    "A Freecode a következő művelethez kér engedélyt. Te döntesz, folytathatja-e.";
pub const PANEL_SUBMIT: &str = "Válasz küldése";
pub const PANEL_REJECT: &str = "Elutasítás";
pub const PANEL_ALWAYS: &str = "Mindig";
pub const PANEL_ONCE: &str = "Egyszer";
pub const PANEL_SCROLL_MORE: &str = "↓ Görgess tovább";
pub const PANEL_BUSY_SEND: &str = "Küldés…";
pub const PANEL_BUSY_CANCEL: &str = "Törlés…";
pub const PANEL_BUSY_REJECT: &str = "Elutasítás…";
pub const PANEL_ERR_SEND: &str = "A válasz küldése nem sikerült.";
pub const PANEL_ERR_CANCEL: &str = "A kérdés törlése nem sikerült.";
pub const PANEL_YES: &str = "Igen";
pub const PANEL_NO: &str = "Nem";
pub const PANEL_OPEN: &str = "Megnyitás";
pub const PANEL_OTHER_SINGLE: &str = "Egyéb válasz…";
pub const PANEL_OTHER_MULTI: &str = "Egyéb, vesszővel elválasztva…";
pub const PANEL_ANSWER: &str = "Válasz";
pub const PANEL_NUMBER: &str = "Szám";

pub fn empty_search(query: &str) -> String {
    format!("Nincs találat erre: {query}")
}

pub fn delete_chat_confirm(title: &str) -> String {
    format!("Biztosan törlöd ezt: „{title}”? A beszélgetés a gépről is törlődik, és nem lehet visszavonni.")
}
