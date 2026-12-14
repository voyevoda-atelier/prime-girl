package org.github.primegirl.port;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.Settings;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.File;
import java.util.ArrayList;
import java.util.List;

/**
 * Launcher entry: makes sure the app may read the game's files and that they
 * are there before the engine starts, then hands over to PrimeGirlActivity
 * (with the same extras).
 *
 * The game's files stay where the player copied them (/sdcard/PrimeGirl), so
 * the app needs "all files access" (Android 11 and later) or the storage
 * permission (Android 10). SDLActivity starts SDL_main as soon as its surface
 * is ready, with no hook to hold it back: asking here, in a plain activity,
 * keeps the engine from looking for the files before access is granted.
 *
 * First launch: the settings page opens by itself; back from it, the game
 * starts if access was granted, otherwise a message with a button to open
 * the settings again is shown. If files are missing, the message lists them
 * with a "Try again" button (the app is not closed).
 */
public class StartActivity extends Activity {
    private static final String ASKED = "asked";
    private static final int REQUEST_STORAGE = 1;
    /** Files the engine cannot start without (case is not significant). */
    private static final String[] REQUIRED = {"p_girl.scr", "p_girl.dat", "p_girl.se", "p_girl.vc", "P_GIRL.EXE"};

    private boolean asked;   // the settings page (or the permission dialog) was opened
    private boolean away;    // paused since then: back from it in onResume
    private TextView message;
    private Button action;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        asked = savedInstanceState != null && savedInstanceState.getBoolean(ASKED);
        if (hasAccess() && missingFiles().isEmpty()) {
            startGame();
            return;
        }
        setContentView(buildView());
        if (!hasAccess()) {
            if (!asked) askForAccess();
            else showRefused();
        } else {
            showMissing();
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (isFinishing()) return;
        if (hasAccess()) {
            if (missingFiles().isEmpty()) startGame();
            else showMissing();
        } else if (asked && away) {
            showRefused();
        }
    }

    @Override
    protected void onPause() {
        super.onPause();
        if (asked) away = true;
    }

    @Override
    protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        out.putBoolean(ASKED, asked);
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(code, permissions, results);
        if (code != REQUEST_STORAGE) return;
        if (!hasAccess()) showRefused();
        else if (missingFiles().isEmpty()) startGame();
        else showMissing();
    }

    private boolean hasAccess() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) return Environment.isExternalStorageManager();
        return checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED;
    }

    private String folder() {
        return PrimeGirlActivity.dataFolder(this, getIntent());
    }

    private List<String> missingFiles() {
        List<String> missing = new ArrayList<>();
        String[] names = new File(folder()).list();
        for (String want : REQUIRED) {
            boolean found = false;
            if (names != null) {
                for (String n : names) {
                    if (n.equalsIgnoreCase(want)) {
                        found = true;
                        break;
                    }
                }
            }
            if (!found) missing.add(want);
        }
        return missing;
    }

    private void askForAccess() {
        asked = true;
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
            requestPermissions(new String[] {Manifest.permission.READ_EXTERNAL_STORAGE}, REQUEST_STORAGE);
            return;
        }
        try {
            startActivity(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                    Uri.parse("package:" + getPackageName())));
        } catch (Exception e) {
            startActivity(new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION));
        }
    }

    private void startGame() {
        Intent game = new Intent(this, PrimeGirlActivity.class);
        Intent from = getIntent();
        if (from != null && from.getExtras() != null) game.putExtras(from.getExtras());
        startActivity(game);
        finish();
        overridePendingTransition(0, 0);
    }

    private void showRefused() {
        if (message == null) return;
        message.setText("PRIME GIRL reads the game's files where you copied them ("
                + folder() + ").\n\n"
                + "For that, it needs access to all files, which has not been granted. "
                + "Tap \"Open settings\" and allow this app to access all files; "
                + "the game starts when you come back.");
        action.setText("Open settings");
        action.setOnClickListener(v -> askForAccess());
    }

    private void showMissing() {
        if (message == null) return;
        message.setText("The game's files were not found in " + folder() + ".\n\n"
                + "Copy there the files of your installed game (Windows): p_girl.scr, "
                + "p_girl.dat, p_girl.se, p_girl.vc, bgm01.mid to bgm16D.mid, "
                + "PGOP.mpg, PGED.mpg and P_GIRL.EXE. The English patch (p_girl.scr, "
                + "p_girl-40.scr, chaines.tsv and the images folder) goes in the "
                + "en folder inside it.\n\nMissing: " + String.join(", ", missingFiles()));
        action.setText("Try again");
        action.setOnClickListener(v -> {
            if (missingFiles().isEmpty()) startGame();
            else showMissing();
        });
    }

    private ViewGroup buildView() {
        float dp = getResources().getDisplayMetrics().density;
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setGravity(Gravity.CENTER);
        int pad = (int) (32 * dp);
        box.setPadding(pad, pad, pad, pad);

        TextView title = new TextView(this);
        title.setText("PRIME GIRL");
        title.setTextColor(Color.WHITE);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 22);
        title.setGravity(Gravity.CENTER);
        box.addView(title);

        message = new TextView(this);
        message.setText("Waiting for access to the game's files…");
        message.setTextColor(Color.rgb(0xdd, 0xdd, 0xdd));
        message.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16);
        message.setGravity(Gravity.CENTER);
        message.setMaxWidth((int) (560 * dp));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.topMargin = (int) (16 * dp);
        lp.bottomMargin = (int) (24 * dp);
        box.addView(message, lp);

        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        buttons.setGravity(Gravity.CENTER);
        action = new Button(this);
        action.setText("Open settings");
        action.setOnClickListener(v -> askForAccess());
        buttons.addView(action);
        Button quit = new Button(this);
        quit.setText("Quit");
        quit.setOnClickListener(v -> finishAndRemoveTask());
        LinearLayout.LayoutParams qp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        qp.leftMargin = (int) (16 * dp);
        buttons.addView(quit, qp);
        box.addView(buttons);

        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.setBackgroundColor(Color.BLACK);
        scroll.addView(box, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        return scroll;
    }
}
