package org.github.primegirl.port;

import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.os.Environment;
import android.util.Log;
import android.view.WindowManager;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileOutputStream;
import java.io.FileReader;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

import org.libsdl.app.SDLActivity;

/**
 * Runs the PRIME GIRL engine (libmain.so, Rust) on the player's game files.
 * Started by StartActivity once the app may read them.
 *
 * Game folder, first found: the intent extra "data"; the first line of
 * data-path.txt in the app's external files folder
 * (Android/data/org.github.primegirl.port/files/); /sdcard/PrimeGirl.
 * It holds the original files as installed on Windows (p_girl.scr, .dat,
 * .se, .vc, bgm*.mid, PGOP.mpg, PGED.mpg, P_GIRL.EXE), never modified.
 *
 * English patch: the folder en/ in the game folder (p_girl.scr,
 * p_girl-40.scr, chaines.tsv, images/), given to the engine as its
 * "correctif" when it holds a script. Nothing else to copy: the Latin font
 * (Arimo) is built into the engine, and a Japanese font is taken from the
 * phone, or else from the APK (Noto Sans CJK JP reduced to Shift-JIS).
 * Optional engine options for the player: options.txt in the game folder
 * or in en/ (separated by spaces or lines; a relative file name is taken
 * from the folder of options.txt).
 *
 * Sound bank: a .sf2 file in the game folder if there is one, otherwise
 * GeneralUser GS shipped in the APK (copied once to the app's private
 * files, where the engine can open it).
 *
 * Saves: the folder save/ in the game folder (/sdcard/PrimeGirl/save/ by
 * default), so that they survive uninstalling the app and are easy to copy.
 * The engine writes nothing else in the game folder. Saves left by earlier
 * builds in the app's private files (files/sauvegardes) are moved there by
 * the engine at the first start (a file already present in save/ is never
 * overwritten).
 * The extra "args" adds engine options (separated by spaces), for tests.
 */
public class PrimeGirlActivity extends SDLActivity {
    private static final String TAG = "PrimeGirl";
    private static final String BANK = "GeneralUser-GS.sf2";
    private static final String JP_FONT = "NotoSansCJKjp-cp932.otf";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        WindowManager.LayoutParams lp = getWindow().getAttributes();
        // Draw under the camera cutout (black bars are drawn by the engine).
        lp.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        // The game runs at 60 images per second: do not drive a 120 Hz panel
        // twice per image.
        lp.preferredRefreshRate = 60f;
        getWindow().setAttributes(lp);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
    }

    @Override
    protected String[] getLibraries() {
        return new String[] {"SDL3", "main"};
    }

    /** Called by SDL on its own thread, just before SDL_main. */
    @Override
    protected String[] getArguments() {
        List<String> args = new ArrayList<>();
        File data = new File(dataFolder(this, getIntent()));
        args.add(data.getAbsolutePath());

        File patch = new File(data, "en");
        if (new File(patch, "p_girl.scr").isFile() || new File(patch, "p_girl-40.scr").isFile()) {
            args.add("--correctif");
            args.add(patch.getAbsolutePath());
        }

        String font = copyAsset("polices", JP_FONT);
        if (font != null) {
            args.add("--police-repli");
            args.add(font);
        }

        String bank = soundBank(data);
        if (bank != null) {
            args.add("--banque");
            args.add(bank);
        }

        args.add("--android-sauvegardes");
        args.add(new File(data, "save").getAbsolutePath());
        args.add("--android-anciennes-sauvegardes");
        args.add(new File(getFilesDir(), "sauvegardes").getAbsolutePath());

        addOptionsFile(args, new File(data, "options.txt"));
        addOptionsFile(args, new File(data, "en/options.txt"));

        Intent i = getIntent();
        String extra = i != null ? i.getStringExtra("args") : null;
        if (extra != null && !extra.trim().isEmpty()) args.addAll(Arrays.asList(extra.trim().split("\\s+")));
        return args.toArray(new String[0]);
    }

    /**
     * The game ended itself (title menu "quit"): the engine's main returned
     * and SDL finished this activity. SDL does not run main twice in one
     * process, so the process ends and the next launch starts afresh.
     */
    @Override
    protected void onDestroy() {
        super.onDestroy();
        if (mSDLMainFinished) System.exit(0);
    }

    static String dataFolder(Context context, Intent i) {
        String data = i != null ? i.getStringExtra("data") : null;
        if (data != null && !data.isEmpty()) return data;
        File ext = context.getExternalFilesDir(null);
        if (ext != null) {
            File f = new File(ext, "data-path.txt");
            if (f.isFile()) {
                try (BufferedReader r = new BufferedReader(new FileReader(f))) {
                    String line = r.readLine();
                    if (line != null && !line.trim().isEmpty()) return line.trim();
                } catch (Exception ignored) {
                }
            }
        }
        return new File(Environment.getExternalStorageDirectory(), "PrimeGirl").getAbsolutePath();
    }

    /** The player's own .sf2 in the game folder, else the bundled bank. */
    private String soundBank(File data) {
        File[] own = data.listFiles((d, name) -> name.toLowerCase().endsWith(".sf2"));
        if (own != null && own.length > 0) {
            Arrays.sort(own);
            return own[0].getAbsolutePath();
        }
        String bank = copyAsset("banques", BANK);
        if (bank == null) Log.w(TAG, "no sound bank in the APK: music is off");
        return bank;
    }

    /**
     * Copies an asset (stored uncompressed) once to the app's private files,
     * where the engine can open it; null if the APK does not have it.
     */
    private String copyAsset(String folder, String name) {
        File dir = new File(getFilesDir(), folder);
        File out = new File(dir, name);
        try (android.content.res.AssetFileDescriptor fd = getAssets().openFd(folder + "/" + name);
             InputStream in = fd.createInputStream()) {
            long size = fd.getLength();
            if (out.isFile() && out.length() == size) return out.getAbsolutePath();
            dir.mkdirs();
            File tmp = new File(dir, name + ".tmp");
            try (OutputStream o = new FileOutputStream(tmp)) {
                byte[] buf = new byte[1 << 16];
                int n;
                while ((n = in.read(buf)) > 0) o.write(buf, 0, n);
            }
            if (!tmp.renameTo(out)) return null;
            return out.getAbsolutePath();
        } catch (Exception e) {
            Log.i(TAG, folder + "/" + name + " not in the APK (" + e + ")");
            return null;
        }
    }

    private static void addOptionsFile(List<String> args, File f) {
        if (!f.isFile()) return;
        try (BufferedReader r = new BufferedReader(new FileReader(f))) {
            String line;
            while ((line = r.readLine()) != null) {
                line = line.trim();
                if (line.isEmpty() || line.startsWith("#")) continue;
                for (String t : line.split("\\s+")) {
                    if (!t.startsWith("-") && !t.startsWith("/")) {
                        File rel = new File(f.getParentFile(), t);
                        if (rel.exists()) t = rel.getAbsolutePath();
                    }
                    args.add(t);
                }
            }
        } catch (Exception e) {
            Log.w(TAG, f + ": " + e);
        }
    }
}
