/*
 * `memory TAB MB`: what the process of each page takes, told when it changes by much. Pages that share a process are
 * told under one of them.
 */

/* the number after `key` in /proc/PID/status; -1: not there */
static long status_number(const char *text, const char *key)
{
    const char *at = strstr(text, key);
    return at ? strtol(at + strlen(key), NULL, 10) : -1;
}

static char *status_of(long pid)
{
    char path[64], *text = NULL;
    g_snprintf(path, sizeof path, "/proc/%ld/status", pid);
    return g_file_get_contents(path, &text, NULL, NULL) ? text : NULL;
}

/* (another engine of the same user names its processes the same way) */
static gboolean ours(long pid)
{
    for (int up = 0; up < 8 && pid > 1; up++) {
        if (pid == getpid())
            return TRUE;
        char *text = status_of(pid);
        pid = text ? status_number(text, "\nPPid:") : 0;
        g_free(text);
    }
    return FALSE;
}

static gboolean measure(gpointer unused)
{
    GDir *proc = g_dir_open("/proc", 0, NULL);
    if (!proc)
        return G_SOURCE_CONTINUE;
    const char *entry;
    while ((entry = g_dir_read_name(proc))) {
        long pid = strtol(entry, NULL, 10);
        if (pid <= 1)
            continue;
        char *text = status_of(pid);
        if (text && g_str_has_prefix(text, "Name:\tmw") && ours(pid)) {
            guint64 web_id = g_ascii_strtoull(text + strlen("Name:\tmw"), NULL, 10);
            long kb = status_number(text, "\nRssAnon:") + status_number(text, "\nRssShmem:") + MAX(status_number(text, "\nVmSwap:"), 0);
            GHashTableIter each;
            gpointer value;
            g_hash_table_iter_init(&each, pages);
            while (g_hash_table_iter_next(&each, NULL, &value)) {
                Page *page = value;
                if (webkit_web_view_get_page_id(page->web) != web_id)
                    continue;
                int mb = (int)(kb / 1024);
                int was = GPOINTER_TO_INT(g_hash_table_lookup(told_memory, GINT_TO_POINTER(page->id)));
                if (ABS(mb - was) > MAX(16, was / 20)) {
                    g_hash_table_insert(told_memory, GINT_TO_POINTER(page->id), GINT_TO_POINTER(mb));
                    printf("memory %d %d\n", page->id, mb);
                    fflush(stdout);
                }
            }
        }
        g_free(text);
    }
    g_dir_close(proc);
    return G_SOURCE_CONTINUE;
}

/* a page that is gone: one with its number is told of afresh */
static void forget_memory(int id)
{
    if (told_memory)
        g_hash_table_remove(told_memory, GINT_TO_POINTER(id));
}

static void watch_memory(void)
{
#ifdef EXTENSION_DIR
    webkit_web_context_set_web_process_extensions_directory(webkit_web_context_get_default(), EXTENSION_DIR);
    told_memory = g_hash_table_new(NULL, NULL);
    g_timeout_add_seconds(2, measure, NULL);
#endif
}
