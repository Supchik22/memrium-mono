package ua.memrium.mobile;

import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.BaseAdapter;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.Switch;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;
import java.util.function.Supplier;

/** A screen over the browser: a title and rows. Bookmarks, history, tabs, settings and the menu are all of these. */
final class Sheet {
    static final class Row {
        String glyph;
        String title = "";
        String detail;
        boolean heading;
        boolean strong;
        /** null: no switch */
        Boolean on;
        String trailing;
        String trailingSays;
        Runnable tap;
        Runnable trail;

        static Row heading(String title) {
            Row r = new Row();
            r.title = title;
            r.heading = true;
            return r;
        }

        static Row of(String glyph, String title, String detail, Runnable tap) {
            Row r = new Row();
            r.glyph = glyph;
            r.title = title;
            r.detail = detail;
            r.tap = tap;
            return r;
        }

        Row with(String glyph, String says, Runnable on) {
            trailing = glyph;
            trailingSays = says;
            trail = on;
            return this;
        }

        Row toggle(boolean now) {
            on = now;
            return this;
        }
    }

    private final Look look;
    private final List<Row> rows = new ArrayList<>();
    private final BaseAdapter adapter;
    private final Supplier<List<Row>> make;
    private Consumer<String> typed;
    final View view;

    /**
     * `low`: only as tall as its rows, at the bottom (the menu). `filter` not null: a search field whose text it gets
     * before the rows are made again. `action`: a button beside the title.
     */
    Sheet(Look look, String title, boolean low, Consumer<String> filter, Row action, Runnable close, Supplier<List<Row>> make) {
        this.look = look;
        this.make = make;
        this.typed = filter;
        LinearLayout box = look.column();
        box.setClickable(true);
        box.setBackground(look.shape(look.bar, low ? 22 : 0));
        if (!low) {
            LinearLayout head = look.row();
            head.setPadding(look.dp(6), look.dp(6), look.dp(6), look.dp(6));
            head.addView(look.button("back", "Back", v -> close.run()), look.dp(48), look.dp(48));
            TextView name = look.bold(title, 20);
            name.setPadding(look.dp(6), 0, 0, 0);
            head.addView(name, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
            if (action != null) head.addView(look.button(action.glyph, action.title, v -> action.tap.run()), look.dp(48), look.dp(48));
            box.addView(head);
        }
        if (filter != null) {
            EditText field = new EditText(look.context);
            field.setSingleLine(true);
            field.setHint("Search");
            field.setTextSize(15);
            field.setTextColor(look.ink);
            field.setHintTextColor(look.dim);
            field.setBackground(look.shape(look.field, 22));
            field.setPadding(look.dp(16), look.dp(10), look.dp(16), look.dp(10));
            field.addTextChangedListener(new TextWatcher() {
                @Override
                public void beforeTextChanged(CharSequence s, int a, int b, int c) {}

                @Override
                public void onTextChanged(CharSequence s, int a, int b, int c) {}

                @Override
                public void afterTextChanged(Editable s) {
                    typed.accept(s.toString());
                    refresh();
                }
            });
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            p.setMargins(look.dp(12), 0, look.dp(12), look.dp(8));
            box.addView(field, p);
        }
        adapter = new BaseAdapter() {
            @Override
            public int getCount() {
                return rows.size();
            }

            @Override
            public Object getItem(int i) {
                return rows.get(i);
            }

            @Override
            public long getItemId(int i) {
                return i;
            }

            @Override
            public View getView(int i, View old, ViewGroup parent) {
                return draw(rows.get(i));
            }
        };
        ListView list = new ListView(look.context);
        list.setDivider(null);
        list.setAdapter(adapter);
        list.setPadding(0, low ? look.dp(8) : 0, 0, look.dp(8));
        list.setClipToPadding(false);
        box.addView(list, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, low ? ViewGroup.LayoutParams.WRAP_CONTENT : 0, low ? 0 : 1));
        if (low) {
            FrameLayout shade = new FrameLayout(look.context);
            shade.setBackgroundColor(0x66000000);
            shade.setOnClickListener(v -> close.run());
            FrameLayout.LayoutParams p = new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM);
            p.setMargins(look.dp(8), look.dp(40), look.dp(8), look.dp(8));
            shade.addView(box, p);
            view = shade;
        } else {
            view = box;
        }
        refresh();
    }

    void refresh() {
        rows.clear();
        rows.addAll(make.get());
        adapter.notifyDataSetChanged();
    }

    private View draw(Row r) {
        if (r.heading) {
            TextView t = look.text(r.title, 13, look.accent);
            t.setPadding(look.dp(20), look.dp(18), look.dp(20), look.dp(6));
            return t;
        }
        LinearLayout row = look.row();
        row.setMinimumHeight(look.dp(52));
        row.setPadding(look.dp(18), look.dp(4), look.dp(8), look.dp(4));
        if (r.glyph != null) {
            ImageView icon = new ImageView(look.context);
            icon.setImageDrawable(new Look.Glyph(r.glyph, r.strong ? look.accent : look.ink, look.dp(20)));
            row.addView(icon);
        }
        LinearLayout words = look.column();
        words.setPadding(r.glyph != null ? look.dp(16) : 0, 0, look.dp(8), 0);
        words.addView(look.line(r.title, 15.5f, r.strong ? look.accent : look.ink));
        if (r.detail != null && !r.detail.isEmpty()) {
            TextView d = look.text(r.detail, 12.5f, look.dim);
            d.setMaxLines(r.on != null || r.trail == null ? 3 : 1);
            d.setEllipsize(android.text.TextUtils.TruncateAt.END);
            words.addView(d);
        }
        row.addView(words, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        if (r.on != null) {
            Switch s = new Switch(look.context);
            s.setChecked(r.on);
            // the row is what is pressed: the switch only shows
            s.setClickable(false);
            s.setFocusable(false);
            row.addView(s);
        }
        if (r.trail != null) {
            row.addView(look.button(r.trailing, r.trailingSays, v -> r.trail.run()), look.dp(44), look.dp(44));
        }
        if (r.tap != null) {
            row.setBackground(look.pressable(null, 0));
            row.setOnClickListener(v -> r.tap.run());
        }
        return row;
    }
}
