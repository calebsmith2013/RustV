// SPDX-License-Identifier: GPL-3.0-only
package org.rustv.android;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Intent;
import android.graphics.Rect;
import android.os.Bundle;
import android.view.View;
import android.view.ViewGroup;
import android.widget.EditText;
import android.widget.TextView;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;

/** Exists only in the disposable test APK. Effects are recorded without executing them. */
public final class Runner extends Instrumentation {
    public static final class Screen extends RustVActivity {
        private String effect, argument;

        @Override protected void onEffect(String action, String value) {
            effect = action;
            argument = value;
        }

        private View clickable(View node) {
            while (!node.hasOnClickListeners() && node.getParent() instanceof View) {
                node = (View) node.getParent();
            }
            return node.hasOnClickListeners() ? node : null;
        }

        private View find(View root, String label, boolean action) {
            if (root.getVisibility() != View.VISIBLE) return null;
            if (label == null && root instanceof EditText) return root;
            if (label != null && root instanceof TextView
                    && label.contentEquals(((TextView) root).getText())) {
                // A heading and its primary button can have the same label.
                return action ? clickable(root) : root;
            }
            if (root instanceof ViewGroup) {
                ViewGroup parent = (ViewGroup) root;
                for (int i = 0; i < parent.getChildCount(); i++) {
                    View found = find(parent.getChildAt(i), label, action);
                    if (found != null) return found;
                }
            }
            return null;
        }

        private View require(String label, boolean action) {
            View view = find(findViewById(android.R.id.content), label, action);
            if (view == null) throw new AssertionError(label == null ? "missing input" : "missing text");
            view.requestRectangleOnScreen(new Rect(0, 0, view.getWidth(), view.getHeight()), true);
            return view;
        }

        private void step(Bridge.Line command) {
            switch (command.kind) {
                case "screen":
                    if (!screenState().equals(command.key)) throw new AssertionError("unexpected screen");
                    return;
                case "label": require(command.label, false); return;
                case "effect":
                    if (!command.key.equals(effect) || !command.label.equals(argument)) {
                        throw new AssertionError("unexpected effect");
                    }
                    effect = argument = null;
                    return;
                case "input": ((EditText) require(null, false)).setText(command.label); return;
                default: break;
            }
            effect = argument = null;
            switch (command.kind) {
                case "tap": {
                    View view = require(command.label, true);
                    if (!view.isEnabled() || !view.performClick()) throw new AssertionError("inactive control");
                    break;
                }
                case "back": onBackAction(); break;
                case "send": send(command.key, command.label); break;
                default: throw new AssertionError("unknown command");
            }
        }
    }

    private Throwable failure;

    @Override public void onCreate(Bundle options) {
        super.onCreate(options);
        start();
    }

    @Override public void onStart() {
        int count = 0;
        Bundle result = new Bundle();
        try (BufferedReader commands = new BufferedReader(new InputStreamReader(
                getTargetContext().getAssets().open("steps.txt"), StandardCharsets.UTF_8))) {
            Screen screen = (Screen) startActivitySync(new Intent(getTargetContext(), Screen.class)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK));
            String row;
            while ((row = commands.readLine()) != null) {
                if (row.isEmpty()) continue;
                count++;
                Bridge.Line step = new Bridge.Line(row);
                waitForIdleSync();
                runOnMainSync(() -> {
                    try { screen.step(step); }
                    catch (Throwable problem) { failure = problem; }
                });
                if (failure != null) throw failure;
            }
            if (count == 0) throw new AssertionError("empty script");
            runOnMainSync(screen::finish);
            result.putString("rustv", "passed " + count);
            finish(Activity.RESULT_OK, result);
        } catch (Throwable problem) {
            String reason = problem instanceof AssertionError ? problem.getMessage() : problem.getClass().getSimpleName();
            result.putString("rustv", "failed at step " + count + " (" + reason + ")");
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}
