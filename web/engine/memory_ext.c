/*
 * Loaded into every web process: names the process after the page it draws ("mw<page id>"), which is how the engine
 * tells what memory a tab takes. (A sandboxed process knows itself only by a number of its own.)
 */
#include <sys/prctl.h>
#include <wpe/webkit-web-process-extension.h>

static void page_created(WebKitWebProcessExtension *extension, WebKitWebPage *page, gpointer unused)
{
    char name[16];
    g_snprintf(name, sizeof name, "mw%" G_GUINT64_FORMAT, webkit_web_page_get_id(page));
    prctl(PR_SET_NAME, name, 0, 0, 0);
}

G_MODULE_EXPORT void webkit_web_process_extension_initialize(WebKitWebProcessExtension *extension)
{
    g_signal_connect(extension, "page-created", G_CALLBACK(page_created), NULL);
}
