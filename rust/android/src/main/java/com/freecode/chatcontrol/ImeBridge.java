package com.freecode.chatcontrol;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.Uri;
import android.os.Build;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;

import java.util.HashSet;
import java.util.Set;

/**
 * A natív Rust felület és az Android rendszer közötti híd.
 *
 * A NativeActivity-nek nincs beépített szövegbeviteli kapcsolata (IME), ezért
 * egy apró, láthatatlan EditText szolgáltatja a szoftveres billentyűzet
 * kapcsolatát. A szöveget statikus mezőkön keresztül olvassa a Rust: a rev
 * számláló nő minden változáskor.
 *
 * Ugyanitt érhető el a vágólap, a megosztott beállítások és az URL megnyitása.
 */
public final class ImeBridge {

    private static final String PREFS = "freecode_lan_prefs";

    private static volatile Activity activity;
    private static EditText edit;

    private static volatile String text = "";
    private static volatile int rev = 0;
    private static volatile int selStart = 0;
    private static volatile int selEnd = 0;
    private static boolean updating = false;

    private ImeBridge() {
    }

    private static int clamp(int value, int length) {
        if (value < 0 || value > length) {
            return length;
        }
        return value;
    }

    private static void runOnUi(Runnable r) {
        Activity a = activity;
        if (a != null) {
            a.runOnUiThread(r);
        }
    }

    /** A láthatatlan EditText létrehozása (a Java főszálon hívandó). */
    public static void setup(final Activity act) {
        if (act == null) {
            return;
        }
        act.runOnUiThread(() -> {
            if (edit != null) {
                return;
            }
            activity = act;
            final EditText e = new EditText(act);
            e.setBackground(null);
            e.setPadding(0, 0, 0, 0);
            e.setTextSize(1f);
            e.setTextColor(0x00000000);
            e.setHintTextColor(0x00000000);
            e.setInputType(InputType.TYPE_CLASS_TEXT
                    | InputType.TYPE_TEXT_FLAG_MULTI_LINE
                    | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
            e.setFocusable(true);
            e.setFocusableInTouchMode(true);
            e.setClickable(false);
            e.setLongClickable(false);
            e.setCursorVisible(false);
            e.addTextChangedListener(new TextWatcher() {
                @Override
                public void beforeTextChanged(CharSequence s, int start, int count, int after) {
                }

                @Override
                public void onTextChanged(CharSequence s, int start, int before, int count) {
                }

                @Override
                public void afterTextChanged(Editable s) {
                    int n = s == null ? 0 : s.length();
                    text = s == null ? "" : s.toString();
                    selStart = clamp(e.getSelectionStart(), n);
                    selEnd = clamp(e.getSelectionEnd(), n);
                    if (!updating) {
                        rev++;
                    }
                }
            });
            FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(1, 1);
            lp.gravity = Gravity.BOTTOM | Gravity.START;
            ViewGroup content = act.findViewById(android.R.id.content);
            if (content == null) {
                content = (ViewGroup) act.getWindow().getDecorView();
            }
            content.addView(e, lp);
            edit = e;
        });
    }

    /** Billentyűzet megjelenítése és a fókusz az EditText-re. */
    public static void show() {
        final Activity a = activity;
        final EditText e = edit;
        if (a == null || e == null) {
            return;
        }
        a.runOnUiThread(() -> {
            if (!e.isAttachedToWindow()) {
                return;
            }
            e.requestFocus();
            InputMethodManager imm =
                    (InputMethodManager) a.getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm != null) {
                imm.showSoftInput(e, InputMethodManager.SHOW_IMPLICIT);
            }
            if (Build.VERSION.SDK_INT >= 30) {
                WindowInsetsController c = e.getWindowInsetsController();
                if (c != null) {
                    c.show(WindowInsets.Type.ime());
                }
            }
        });
    }

    /** Billentyűzet elrejtése és a fókusz elvétele. */
    public static void hide() {
        final Activity a = activity;
        final EditText e = edit;
        if (a == null || e == null) {
            return;
        }
        a.runOnUiThread(() -> {
            InputMethodManager imm =
                    (InputMethodManager) a.getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm != null) {
                imm.hideSoftInputFromWindow(e.getWindowToken(), 0);
            }
            if (Build.VERSION.SDK_INT >= 30) {
                WindowInsetsController c = e.getWindowInsetsController();
                if (c != null) {
                    c.hide(WindowInsets.Type.ime());
                }
            }
            e.clearFocus();
        });
    }

    /** A szoftveres billentyűzet által takart terület magassága képpontban. */
    public static int imeHeight() {
        final Activity a = activity;
        if (a == null) {
            return 0;
        }
        try {
            android.view.View decor = a.getWindow().getDecorView();
            if (Build.VERSION.SDK_INT >= 30) {
                WindowInsets wi = decor.getRootWindowInsets();
                if (wi != null) {
                    return wi.getInsets(WindowInsets.Type.ime()).bottom;
                }
                return 0;
            }
            android.graphics.Rect r = new android.graphics.Rect();
            decor.getWindowVisibleDisplayFrame(r);
            int screenH = a.getResources().getDisplayMetrics().heightPixels;
            int above = r.bottom;
            int rest = screenH - above;
            return rest > 0 ? rest : 0;
        } catch (Throwable t) {
            return 0;
        }
    }

    /** A státuszsáv (és a kijelzőkivágás) magassága képpontban. */
    public static int statusBarHeight() {
        final Activity a = activity;
        if (a == null) {
            return 0;
        }
        try {
            android.view.View decor = a.getWindow().getDecorView();
            WindowInsets wi = decor.getRootWindowInsets();
            if (wi != null) {
                if (Build.VERSION.SDK_INT >= 30) {
                    return wi.getInsets(
                            WindowInsets.Type.statusBars()
                                    | WindowInsets.Type.displayCutout()).top;
                }
                return wi.getSystemWindowInsetTop();
            }
            if (Build.VERSION.SDK_INT >= 30) {
                return 0;
            }
            int id = a.getResources().getIdentifier("status_bar_height", "dimen", "android");
            return id > 0 ? a.getResources().getDimensionPixelSize(id) : 0;
        } catch (Throwable t) {
            return 0;
        }
    }

    /** Az alsó navigációs sáv magassága képpontban (nyitott IME mellett 0). */
    public static int navBarHeight() {
        final Activity a = activity;
        if (a == null) {
            return 0;
        }
        try {
            if (imeHeight() > 0) {
                return 0;
            }
            android.view.View decor = a.getWindow().getDecorView();
            WindowInsets wi = decor.getRootWindowInsets();
            int stable = 0;
            if (wi != null) {
                if (Build.VERSION.SDK_INT >= 30) {
                    stable = Math.max(
                            wi.getStableInsetBottom(),
                            wi.getInsets(WindowInsets.Type.navigationBars()
                                    | WindowInsets.Type.displayCutout()).bottom);
                } else {
                    stable = wi.getStableInsetBottom();
                }
            }
            if (stable <= 0) {
                int id = a.getResources().getIdentifier("navigation_bar_height", "dimen", "android");
                if (id > 0) {
                    stable = a.getResources().getDimensionPixelSize(id);
                }
            }
            return Math.max(0, stable);
        } catch (Throwable t) {
            return 0;
        }
    }

    /** Egysoros vagy többsoros beviteli mód beállítása. */
    public static void setMultiline(final boolean multiline) {
        final Activity a = activity;
        final EditText e = edit;
        if (a == null || e == null) {
            return;
        }
        a.runOnUiThread(() -> {
            int type = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES;
            if (multiline) {
                type |= InputType.TYPE_TEXT_FLAG_MULTI_LINE;
            }
            if (e.getInputType() != type) {
                Editable ed = e.getText();
                int len = ed == null ? 0 : ed.length();
                int s = clamp(e.getSelectionStart(), len);
                int t = clamp(e.getSelectionEnd(), len);
                updating = true;
                e.setInputType(type);
                e.setSelection(Math.min(s, t), Math.max(s, t));
                updating = false;
            }
        });
    }

    /** A teljes szöveg beállítása (a kurzor a végére kerül). */
    public static void setText(final String value) {
        final Activity a = activity;
        final EditText e = edit;
        if (a == null || e == null) {
            return;
        }
        final String v = value == null ? "" : value;
        a.runOnUiThread(() -> {
            updating = true;
            e.setText(v);
            int n = v.length();
            e.setSelection(n, n);
            updating = false;
            text = v;
            selStart = n;
            selEnd = n;
            rev++;
        });
    }

    /** Szöveg beszúrása a kurzor helyére. */
    public static void insertText(final String value) {
        final Activity a = activity;
        final EditText e = edit;
        if (a == null || e == null || value == null) {
            return;
        }
        a.runOnUiThread(() -> {
            Editable ed = e.getText();
            if (ed == null) {
                return;
            }
            int len = ed.length();
            int s = Math.max(0, Math.min(e.getSelectionStart(), len));
            int t = Math.max(0, Math.min(e.getSelectionEnd(), len));
            if (s > t) {
                int x = s;
                s = t;
                t = x;
            }
            ed.replace(s, t, value);
        });
    }

    /** A vágólap tartalmának olvasása. */
    public static String clipboardGet() {
        final Activity a = activity;
        if (a == null) {
            return "";
        }
        try {
            ClipboardManager cm =
                    (ClipboardManager) a.getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm == null || !cm.hasPrimaryClip()) {
                return "";
            }
            ClipData clip = cm.getPrimaryClip();
            if (clip == null || clip.getItemCount() == 0) {
                return "";
            }
            CharSequence cs = clip.getItemAt(0).coerceToText(a);
            return cs == null ? "" : cs.toString();
        } catch (Throwable t) {
            return "";
        }
    }

    /** Szöveg a vágólapra. */
    public static void clipboardSet(final String value) {
        runOnUi(() -> {
            Activity a = activity;
            if (a == null) {
                return;
            }
            try {
                ClipboardManager cm =
                        (ClipboardManager) a.getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm != null) {
                    cm.setPrimaryClip(ClipData.newPlainText(
                            "Freecode", value == null ? "" : value));
                }
            } catch (Throwable ignored) {
            }
        });
    }

    /** Az app látható-e (előtérben van-e az ablaka). */
    public static boolean appVisible() {
        final Activity a = activity;
        if (a == null) {
            return false;
        }
        try {
            return a.hasWindowFocus() && !a.isFinishing();
        } catch (Throwable t) {
            return true;
        }
    }

    /** Indító intent szöveges extra (automatizálási / mélyhivatkozási hook). */
    public static String launchExtra(final String key) {
        final Activity a = activity;
        if (a == null || key == null) {
            return "";
        }
        try {
            Intent it = a.getIntent();
            if (it == null) {
                return "";
            }
            String v = it.getStringExtra(key);
            return v == null ? "" : v;
        } catch (Throwable t) {
            return "";
        }
    }

    /** Az app privát fájlmappája (pl. a helyi gyorsítótárhoz). */
    public static String filesDir() {
        final Activity a = activity;
        if (a == null) {
            return "";
        }
        java.io.File f = a.getFilesDir();
        return f == null ? "" : f.getAbsolutePath();
    }

    /** URL megnyitása a rendszer böngészőjében. */
    public static void openUrl(final String url) {
        final Activity a = activity;
        if (a == null || url == null || url.isEmpty()) {
            return;
        }
        a.runOnUiThread(() -> {
            try {
                Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                a.startActivity(intent);
            } catch (Throwable ignored) {
            }
        });
    }

    // ------------------------------------------------------------ beállítások

    private static SharedPreferences prefs() {
        Activity a = activity;
        if (a == null) {
            return null;
        }
        return a.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    public static String prefGetString(String key, String def) {
        SharedPreferences p = prefs();
        String fallback = def == null ? "" : def;
        if (p == null) {
            return fallback;
        }
        String v = p.getString(key, fallback);
        return v == null ? "" : v;
    }

    public static void prefSetString(String key, String value) {
        SharedPreferences p = prefs();
        if (p != null) {
            p.edit().putString(key, value == null ? "" : value).apply();
        }
    }

    public static boolean prefGetBool(String key, boolean def) {
        SharedPreferences p = prefs();
        return p == null ? def : p.getBoolean(key, def);
    }

    public static void prefSetBool(String key, boolean value) {
        SharedPreferences p = prefs();
        if (p != null) {
            p.edit().putBoolean(key, value).apply();
        }
    }

    /** StringSet beállítás olvasása: az elemeket soronként fűzi össze. */
    public static String prefGetSet(String key) {
        SharedPreferences p = prefs();
        if (p == null) {
            return "";
        }
        Set<String> set = p.getStringSet(key, null);
        if (set == null || set.isEmpty()) {
            return "";
        }
        StringBuilder sb = new StringBuilder();
        for (String s : set) {
            if (s == null || s.isEmpty()) {
                continue;
            }
            if (sb.length() > 0) {
                sb.append('\n');
            }
            sb.append(s);
        }
        return sb.toString();
    }

    /** StringSet beállítás írása: a soronként tagolt szöveget tárolja. */
    public static void prefSetSet(String key, String joined) {
        SharedPreferences p = prefs();
        if (p == null) {
            return;
        }
        Set<String> set = new HashSet<>();
        if (joined != null && !joined.isEmpty()) {
            for (String s : joined.split("\n")) {
                if (!s.isEmpty()) {
                    set.add(s);
                }
            }
        }
        p.edit().putStringSet(key, set).apply();
    }

    public static void prefRemove(String key) {
        SharedPreferences p = prefs();
        if (p != null) {
            p.edit().remove(key).apply();
        }
    }
}
