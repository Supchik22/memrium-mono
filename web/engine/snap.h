/*
 * `snap`: the picture of the shown page, as it is on screen now (a video's frame too), into the file beside the frames'
 * (`….snap`, BGRA); answered `snapped 0 W H`, with 0 0 when there is none.
 */
static char *snap_file;

static void snap(void)
{
    const guint8 *pixels = NULL;
    GBytes *bytes = NULL;
    int w = 0, h = 0;
    WPEBuffer *buffer = sharing && shown ? g_hash_table_lookup(held, GINT_TO_POINTER(last_handed)) : NULL;
    if (buffer && view_of(buffer) == shown->view) {
        bytes = wpe_buffer_import_to_pixels(buffer, NULL);
        w = wpe_buffer_get_width(buffer);
        h = wpe_buffer_get_height(buffer);
        if (bytes && g_bytes_get_size(bytes) >= (gsize)w * h * 4)
            pixels = g_bytes_get_data(bytes, NULL);
    } else if (shown && kept_id == shown->id) {
        pixels = kept;
        w = kept_w;
        h = kept_h;
    }
    gboolean done = pixels && g_file_set_contents(snap_file, (const char *)pixels, (gssize)w * h * 4, NULL);
    printf("snapped 0 %d %d\n", done ? w : 0, done ? h : 0);
    fflush(stdout);
    if (bytes)
        g_bytes_unref(bytes);
}
