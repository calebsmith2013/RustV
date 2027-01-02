// SPDX-License-Identifier: GPL-3.0-only
package org.rustv.android;

import android.app.Activity;
import android.content.res.ColorStateList;
import android.graphics.Insets;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.os.Build;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;
import java.util.List;

/**
 * A vertical native screen whose content and navigation come from android_event.
 * A subclass can handle named platform operations in onEffect. Run dispatch on
 * the UI thread and move blocking operations to a worker.
 */
public class RustVActivity extends Activity {
    private static final int MATCH = ViewGroup.LayoutParams.MATCH_PARENT;
    private static final int WRAP = ViewGroup.LayoutParams.WRAP_CONTENT;
    private String state = "";
    private EditText input;
    private Palette colors;

    public static final class Palette {
        public final int background, surface, border, text, muted, accent, onAccent;
        public final boolean light;

        public Palette(int background, int surface, int border, int text, int muted,
                       int accent, int onAccent, boolean light) {
            this.background = background;
            this.surface = surface;
            this.border = border;
            this.text = text;
            this.muted = muted;
            this.accent = accent;
            this.onAccent = onAccent;
            this.light = light;
        }
    }

    protected Palette palette() {
        return new Palette(0xff0b1020, 0xff121b30, 0xff31415f, 0xfff1f4fc,
                           0xffb9c3d8, 0xffff9766, 0xff211008, false);
    }

    @Override @SuppressWarnings("deprecation")
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        // Target API 35 already uses edge-to-edge on Android 15 and newer.
        if (Build.VERSION.SDK_INT < 35 || getApplicationInfo().targetSdkVersion < 35) {
            getWindow().setDecorFitsSystemWindows(false);
        }
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::onBackAction);
        }
        onStartScreen(saved);
    }

    /** The default always starts from application state, including after rotation. */
    protected void onStartScreen(Bundle saved) {
        send("start", "");
    }

    @Override @SuppressWarnings("deprecation")
    public void onBackPressed() {
        onBackAction();
    }

    protected void onBackAction() {
        send("back", state);
    }

    /** Override to implement a closed set of operations. Do not evaluate command strings. */
    protected void onEffect(String action, String value) {
        if ("finish".equals(action)) finish();
        else throw new IllegalArgumentException("Unknown RustV effect");
    }

    protected final String screenState() {
        return state;
    }

    protected final void send(String action, String value) {
        if (isFinishing() || isDestroyed()) return;
        List<Bridge.Line> response = Bridge.parse(Bridge.dispatch(action, value));
        Bridge.Line first = response.get(0);
        if ("effect".equals(first.kind)) {
            onEffect(first.key, first.label);
            return;
        }
        colors = palette();
        state = first.key;
        input = null;
        LinearLayout column = column();
        column.setPadding(dp(24), dp(28), dp(24), dp(32));
        if (!first.label.isEmpty()) add(column, brand(first.label), 0);
        for (int i = 1; i < response.size(); i++) {
            Bridge.Line field = response.get(i);
            if (!field.kind.equals("metric")) render(column, field);
            else if (i + 1 < response.size() && response.get(i + 1).kind.equals("metric")) {
                add(column, pair(field, response.get(++i)), 12);
            } else add(column, metric(field), 12);
        }
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        FrameLayout holder = new FrameLayout(this);
        holder.addView(column, new FrameLayout.LayoutParams(MATCH, WRAP, Gravity.TOP | Gravity.CENTER_HORIZONTAL));
        // Bound line length on tablets, and respond to split-screen changes.
        holder.addOnLayoutChangeListener((v, l, t, r, b, ol, ot, or, ob) -> {
            int width = Math.min(r - l, dp(580));
            if (width > 0 && column.getLayoutParams().width != width) {
                ViewGroup.LayoutParams params = column.getLayoutParams();
                params.width = width;
                column.setLayoutParams(params);
            }
        });
        scroll.addView(holder, new FrameLayout.LayoutParams(MATCH, WRAP));
        showContent(scroll, colors);
    }

    /** Apply safe-area insets to a full-window Android view with no existing padding. */
    protected final void showContent(View root, Palette theme) {
        root.setBackgroundColor(theme.background);
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            Insets area = insets.getInsets(WindowInsets.Type.systemBars()
                    | WindowInsets.Type.ime() | WindowInsets.Type.displayCutout());
            v.setPadding(area.left, area.top, area.right, area.bottom);
            return WindowInsets.CONSUMED;
        });
        setContentView(root);
        WindowInsetsController controller = root.getWindowInsetsController();
        int darkIcons = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
        if (controller != null) controller.setSystemBarsAppearance(theme.light ? darkIcons : 0, darkIcons);
        root.requestApplyInsets();
    }

    protected final int dp(int amount) {
        return Math.round(amount * getResources().getDisplayMetrics().density);
    }

    /** Supply an optional decorative icon from trusted application resources. */
    protected Drawable rowIcon(String action) { return null; }

    private LinearLayout column() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        return box;
    }

    private LinearLayout line() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.HORIZONTAL);
        box.setGravity(Gravity.CENTER_VERTICAL);
        return box;
    }

    private void add(LinearLayout parent, View child, int top) {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(MATCH, WRAP);
        params.topMargin = dp(top);
        parent.addView(child, params);
    }

    private TextView text(String label, int size, int color, boolean bold) {
        TextView view = new TextView(this);
        view.setText(label);
        view.setTextColor(color);
        view.setTextSize(size);
        view.setTypeface(Typeface.create("sans-serif", bold ? Typeface.BOLD : Typeface.NORMAL));
        view.setLineSpacing(dp(3), 1f);
        view.setIncludeFontPadding(false);
        return view;
    }

    private View brand(String caption) {
        LinearLayout box = line();
        if (getApplicationInfo().icon != 0) {
            ImageView logo = new ImageView(this);
            logo.setImageDrawable(getApplicationInfo().loadIcon(getPackageManager()));
            logo.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(dp(42), dp(42));
            params.setMarginEnd(dp(12));
            box.addView(logo, params);
        }
        box.addView(text(caption, 17, colors.text, true));
        return box;
    }

    private GradientDrawable shape(int fill, boolean outline) {
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(fill);
        bg.setCornerRadius(dp(16));
        if (outline) bg.setStroke(dp(1), colors.border);
        return bg;
    }

    private void activate(View view, String action, boolean primary) {
        int fill = primary ? colors.accent : colors.surface;
        view.setBackground(new RippleDrawable(ColorStateList.valueOf(0x35828da3),
                shape(fill, !primary), shape(0xffffffff, false)));
        view.setFocusable(true);
        view.setOnClickListener(v -> send(action, input == null ? "" : input.getText().toString()));
    }

    private View metric(Bridge.Line field) {
        LinearLayout box = column();
        box.setScreenReaderFocusable(true);
        box.setPadding(dp(16), dp(15), dp(16), dp(15));
        box.setBackground(shape(colors.surface, true));
        box.addView(text(field.label, 14, colors.muted, false));
        add(box, text(field.detail, 28, colors.accent, true), 6);
        return box;
    }

    private View pair(Bridge.Line first, Bridge.Line second) {
        View left = metric(first);
        View right = metric(second);
        float scale = Math.max(1, getResources().getConfiguration().fontScale);
        // Reflow when either the numbers or the labels need more room.
        int minimum = (int) (dp(292) * scale);
        for (View card : new View[]{left, right}) {
            card.measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.UNSPECIFIED);
            minimum = Math.max(minimum, card.getMeasuredWidth() * 2 + dp(12));
        }
        final int required = minimum;
        LinearLayout pair = new LinearLayout(this) {
            @Override protected void onMeasure(int width, int height) {
                boolean stack = MeasureSpec.getSize(width) < required;
                int direction = stack ? VERTICAL : HORIZONTAL;
                if (getOrientation() != direction || left.getLayoutParams().width == WRAP) {
                    setOrientation(direction);
                    left.setLayoutParams(stack ? new LayoutParams(MATCH, WRAP) : new LayoutParams(0, MATCH, 1));
                    LayoutParams last = stack ? new LayoutParams(MATCH, WRAP) : new LayoutParams(0, MATCH, 1);
                    if (stack) last.topMargin = dp(12);
                    else last.setMarginStart(dp(12));
                    right.setLayoutParams(last);
                }
                super.onMeasure(width, height);
            }
        };
        pair.addView(left, WRAP, WRAP);
        pair.addView(right, WRAP, WRAP);
        return pair;
    }

    private void render(LinearLayout column, Bridge.Line field) {
        switch (field.kind) {
            case "heading":
            case "section": {
                boolean big = field.kind.equals("heading");
                TextView title = text(field.label, big ? 31 : 17, colors.text, true);
                title.setAccessibilityHeading(true);
                if (big) title.setLetterSpacing(-.03f);
                add(column, title, big ? 32 : 26);
                break;
            }
            case "text":
                add(column, text(field.label, 16, colors.muted, false), 12);
                break;
            case "code": {
                TextView code = text(field.label, 26, colors.accent, true);
                code.setTypeface(Typeface.MONOSPACE);
                code.setLetterSpacing(.1f);
                code.setGravity(Gravity.CENTER);
                code.setBackground(shape(colors.surface, true));
                code.setPadding(dp(12), dp(20), dp(12), dp(20));
                add(column, code, 20);
                break;
            }
            case "input": {
                if (input != null) throw new IllegalArgumentException("Only one RustV input per screen");
                input = new EditText(this);
                input.setSingleLine();
                input.setFilters(new android.text.InputFilter[]{new android.text.InputFilter.LengthFilter(4096)});
                input.setTextSize(17);
                input.setHint(field.label);
                input.setText(field.detail);
                input.setTextColor(colors.text);
                input.setHintTextColor(colors.muted);
                input.setBackground(shape(colors.surface, true));
                input.setPadding(dp(16), dp(14), dp(16), dp(14));
                input.setMinimumHeight(dp(52));
                add(column, input, 22);
                break;
            }
            case "button":
            case "secondary": {
                boolean primary = field.kind.equals("button");
                Button button = new Button(this);
                button.setText(field.label);
                button.setTextColor(primary ? colors.onAccent : colors.text);
                button.setAllCaps(false);
                button.setTypeface(Typeface.DEFAULT_BOLD);
                button.setTextSize(16);
                button.setElevation(0);
                button.setStateListAnimator(null);
                button.setMinHeight(dp(54));
                button.setPadding(dp(18), dp(13), dp(18), dp(13));
                activate(button, field.key, primary);
                add(column, button, primary ? 24 : 12);
                break;
            }
            case "row":
            case "note": {
                LinearLayout box = line();
                box.setScreenReaderFocusable(true);
                Drawable icon = field.kind.equals("row") ? rowIcon(field.key) : null;
                if (icon != null) {
                    ImageView image = new ImageView(this);
                    image.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
                    image.setImageDrawable(icon);
                    image.setImageTintList(ColorStateList.valueOf(colors.accent));
                    LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(dp(23), dp(23));
                    params.setMarginEnd(dp(14));
                    box.addView(image, params);
                }
                LinearLayout body = column();
                body.addView(text(field.label, 16, colors.text, true));
                if (!field.detail.isEmpty()) add(body, text(field.detail, 14, colors.muted, false), 5);
                box.addView(body, new LinearLayout.LayoutParams(0, WRAP, 1));
                box.setMinimumHeight(dp(56));
                box.setPadding(dp(18), dp(15), dp(18), dp(15));
                if (field.kind.equals("row")) {
                    TextView arrow = text(getResources().getConfiguration().getLayoutDirection() == View.LAYOUT_DIRECTION_RTL
                            ? "‹" : "›", 24, colors.accent, false);
                    arrow.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
                    arrow.setPaddingRelative(dp(12), 0, 0, 0);
                    box.addView(arrow);
                    activate(box, field.key, false);
                } else box.setBackground(shape(colors.surface, true));
                add(column, box, 12);
                break;
            }
            case "progress": {
                LinearLayout box = line();
                ProgressBar progress = new ProgressBar(this);
                progress.setIndeterminateTintList(ColorStateList.valueOf(colors.accent));
                box.addView(progress, new LinearLayout.LayoutParams(dp(24), dp(24)));
                TextView label = text(field.label, 16, colors.muted, false);
                label.setPaddingRelative(dp(14), 0, 0, 0);
                label.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
                box.addView(label);
                add(column, box, 24);
                break;
            }
            default: throw new IllegalArgumentException("Unknown RustV control");
        }
    }
}
