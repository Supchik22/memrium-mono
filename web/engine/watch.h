/*
 * Watching a part of a page. `pick` answers `picked TAB SELECTOR<tab>TEXT` for what is selected on the shown page;
 * `check N URL SELECTOR` loads the page unseen and answers `checked N TEXT`, or `unchecked N` when the part is not
 * there (or the page did not come). Both look from a world of their own, so the page cannot stand in the way.
 */
#define CHECK_WAIT 4
#define CHECK_MOST 45

static const char pick_js[] =
    "const s=getSelection();if(!s.rangeCount||s.isCollapsed)return '';"
    "let e=s.getRangeAt(0).commonAncestorContainer;if(e.nodeType!==1)e=e.parentElement;const path=[];"
    "for(let n=e;n&&n!==document.documentElement;n=n.parentElement){"
    "if(n.id&&document.querySelectorAll('#'+CSS.escape(n.id)).length===1){path.unshift('#'+CSS.escape(n.id));break}"
    "let i=1;for(let p=n;(p=p.previousElementSibling);)if(p.tagName===n.tagName)i++;"
    "path.unshift(CSS.escape(n.localName)+':nth-of-type('+i+')')}"
    "return path.join('>')+'\\t'+e.innerText.replace(/\\s+/g,' ').trim().slice(0,400)";
static const char read_js[] =
    "const e=document.querySelector(s);return e?e.innerText.replace(/\\s+/g,' ').trim().slice(0,400):null";

typedef struct {
    int number;
    char *selector;
    guint timer;
    gboolean reading;
} Check;

/* number → Check; its page is kept under the id -number */
static GHashTable *checks;

static void check_free(gpointer data)
{
    Check *check = data;
    if (check->timer)
        g_source_remove(check->timer);
    g_free(check->selector);
    g_free(check);
}

static void check_done(int number, const char *text)
{
    if (!g_hash_table_contains(checks, GINT_TO_POINTER(number)))
        return;
    if (text)
        say("checked", number, text);
    else
        say("unchecked", number, "");
    Page *page = g_hash_table_lookup(pages, GINT_TO_POINTER(-number));
    if (page)
        close_page(page);
    g_hash_table_remove(checks, GINT_TO_POINTER(number));
}

static char *string_of(GObject *source, GAsyncResult *result)
{
    JSCValue *value = webkit_web_view_call_async_javascript_function_finish(WEBKIT_WEB_VIEW(source), result, NULL);
    char *text = value && jsc_value_is_string(value) ? jsc_value_to_string(value) : NULL;
    if (value)
        g_object_unref(value);
    return text;
}

static void check_read(GObject *source, GAsyncResult *result, gpointer number)
{
    char *text = string_of(source, result);
    check_done(GPOINTER_TO_INT(number), text);
    g_free(text);
}

static gboolean check_due(gpointer number)
{
    Check *check = g_hash_table_lookup(checks, number);
    if (!check)
        return G_SOURCE_REMOVE;
    check->timer = 0;
    Page *page = g_hash_table_lookup(pages, GINT_TO_POINTER(-check->number));
    if (check->reading || !page) {
        check_done(check->number, NULL);
        return G_SOURCE_REMOVE;
    }
    check->reading = TRUE;
    /* (and no longer than this for the answer) */
    check->timer = g_timeout_add_seconds(10, check_due, number);
    GVariantBuilder args;
    g_variant_builder_init(&args, G_VARIANT_TYPE_VARDICT);
    g_variant_builder_add(&args, "{sv}", "s", g_variant_new_string(check->selector));
    webkit_web_view_call_async_javascript_function(page->web, read_js, -1, g_variant_builder_end(&args), "memrium", NULL, NULL, check_read, number);
    return G_SOURCE_REMOVE;
}

/* the page is there: what it fills in by itself is given a moment */
static void check_loaded(WebKitWebView *web, WebKitLoadEvent event, gpointer number)
{
    Check *check = g_hash_table_lookup(checks, number);
    if (!check || check->reading || event != WEBKIT_LOAD_FINISHED)
        return;
    if (check->timer)
        g_source_remove(check->timer);
    check->timer = g_timeout_add_seconds(CHECK_WAIT, check_due, number);
}

static void check_start(int number, const char *url, const char *selector)
{
    if (number <= 0 || g_hash_table_contains(checks, GINT_TO_POINTER(number)))
        return;
    Check *check = g_new0(Check, 1);
    check->number = number;
    check->selector = g_strdup(selector);
    g_hash_table_insert(checks, GINT_TO_POINTER(number), check);
    Page *page = add_page(-number, NULL);
    wpe_view_set_visible(page->view, FALSE);
    webkit_web_view_set_is_muted(page->web, TRUE);
    g_signal_connect(page->web, "load-changed", G_CALLBACK(check_loaded), GINT_TO_POINTER(number));
    check->timer = g_timeout_add_seconds(CHECK_MOST, check_due, GINT_TO_POINTER(number));
    webkit_web_view_load_uri(page->web, url);
    /* (a check that ran out of time reads nothing) */
}

static void picked(GObject *source, GAsyncResult *result, gpointer tab)
{
    char *text = string_of(source, result);
    say("picked", GPOINTER_TO_INT(tab), text ? text : "");
    g_free(text);
}

/* True when the line was one of these. */
static gboolean watch_command(const char *line)
{
    int number, at = 0;
    char url[4096];
    if (!strcmp(line, "pick")) {
        if (shown)
            webkit_web_view_call_async_javascript_function(shown->web, pick_js, -1, NULL, "memrium", NULL, NULL, picked, GINT_TO_POINTER(shown->id));
        return TRUE;
    }
    if (sscanf(line, "check %d %4095s %n", &number, url, &at) == 2 && at) {
        check_start(number, url, line + at);
        return TRUE;
    }
    return FALSE;
}
