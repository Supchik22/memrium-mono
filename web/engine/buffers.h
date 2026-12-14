/*
 * The page's buffers handed to the browser as they are (dmabuf), without reading their pixels back.
 *
 * The browser gives the engine one end of a socket (its number in MEMRIUM_WEB_BUFFERS). A buffer is introduced once: the
 * line `buffer N W H FORMAT MODIFIER PLANES {OFFSET STRIDE}` goes on standard output and its file descriptors over the
 * socket (one message a buffer, in the same order). `dmabuf TAB N` then says that page TAB has a new picture in buffer N;
 * the buffer is not drawn into again until the browser answers `release N`. `gone N`: the buffer is no more.
 *
 * `share 1 FORMAT:MODIFIER …` names what the browser's compositor takes (DRM fourcc and modifier, decimal): the pages are
 * drawn in one of those from then on.
 *
 * A page has at most `HELD_MOST` buffers out. A browser that answers nothing (its window is covered, so it draws
 * nothing and reads nothing) stops the page's drawing instead of making it take a new buffer for every frame, which
 * fills all of memory within seconds.
 *
 * The headless display lets go of a buffer as soon as the next one is made, so its views get a `render_buffer` of our own.
 */
#include <poll.h>
#include <sys/socket.h>

static int buffers_fd = -1;
/* the browser asked for buffers */
static gboolean sharing;
static int next_buffer = 1;
/* the buffers the browser has: number → WPEBuffer (a reference) */
static GHashTable *held;

#define HELD_MOST 4

typedef struct {
    WPEView *view;
    GSource *timer;
    WPEBuffer *pending;
    /* the last that was not handed over: let go of when the next is */
    WPEBuffer *idle;
    gint64 last;
} Pace;

static WPEView *view_of(WPEBuffer *buffer)
{
    return g_object_get_data(G_OBJECT(buffer), "memrium-view");
}

/* what the compositor takes, as WebKit is told */
static WPEBufferFormats *wanted_formats;

static WPEBufferFormats *preferred_formats(WPEToplevel *top)
{
    return wanted_formats;
}

/* False when the list names nothing. */
static gboolean want_formats(WPEDisplay *display, const char *list)
{
    WPEBufferFormatsBuilder *builder = wpe_buffer_formats_builder_new(wpe_display_get_drm_device(display));
    wpe_buffer_formats_builder_append_group(builder, NULL, WPE_BUFFER_FORMAT_USAGE_RENDERING);
    int count = 0, used;
    guint32 format;
    guint64 modifier;
    for (; sscanf(list, " %u:%" G_GUINT64_FORMAT "%n", &format, &modifier, &used) == 2; list += used, count++)
        wpe_buffer_formats_builder_append_format(builder, format, modifier);
    WPEBufferFormats *formats = wpe_buffer_formats_builder_end(builder);
    if (!count) {
        g_object_unref(formats);
        return FALSE;
    }
    g_set_object(&wanted_formats, formats);
    g_object_unref(formats);
    return TRUE;
}

/* the toplevel of a page asks us for formats, and is told when the answer changed */
static void tell_formats(WPEView *view)
{
    WPEToplevel *top = wpe_view_get_toplevel(view);
    if (!top)
        return;
    WPE_TOPLEVEL_GET_CLASS(top)->get_preferred_buffer_formats = preferred_formats;
    if (wanted_formats)
        wpe_toplevel_preferred_buffer_formats_changed(top);
}

static void buffer_gone(gpointer number)
{
    printf("gone %d\n", GPOINTER_TO_INT(number));
    fflush(stdout);
}

static int introduce(WPEBuffer *buffer)
{
    int number = GPOINTER_TO_INT(g_object_get_data(G_OBJECT(buffer), "memrium-number"));
    if (number)
        return number;
    WPEBufferDMABuf *dma = WPE_BUFFER_DMA_BUF(buffer);
    int planes = (int)wpe_buffer_dma_buf_get_n_planes(dma);
    if (planes < 1 || planes > 4)
        return 0;
    int fds[4];
    for (int i = 0; i < planes; i++)
        fds[i] = wpe_buffer_dma_buf_get_fd(dma, i);
    char byte = 'b';
    struct iovec io = { &byte, 1 };
    union {
        struct cmsghdr head;
        char room[CMSG_SPACE(sizeof fds)];
    } control;
    memset(&control, 0, sizeof control);
    struct msghdr message = { .msg_iov = &io, .msg_iovlen = 1, .msg_control = control.room, .msg_controllen = CMSG_SPACE(planes * sizeof(int)) };
    struct cmsghdr *c = CMSG_FIRSTHDR(&message);
    c->cmsg_level = SOL_SOCKET;
    c->cmsg_type = SCM_RIGHTS;
    c->cmsg_len = CMSG_LEN(planes * sizeof(int));
    memcpy(CMSG_DATA(c), fds, planes * sizeof(int));
    if (sendmsg(buffers_fd, &message, MSG_NOSIGNAL) != 1)
        return 0;
    number = next_buffer++;
    printf("buffer %d %d %d %u %" G_GUINT64_FORMAT " %d", number, wpe_buffer_get_width(buffer), wpe_buffer_get_height(buffer),
        wpe_buffer_dma_buf_get_format(dma), wpe_buffer_dma_buf_get_modifier(dma), planes);
    for (int i = 0; i < planes; i++)
        printf(" %u %u", wpe_buffer_dma_buf_get_offset(dma, i), wpe_buffer_dma_buf_get_stride(dma, i));
    printf("\n");
    g_object_set_data_full(G_OBJECT(buffer), "memrium-number", GINT_TO_POINTER(number), buffer_gone);
    return number;
}

static void note_handed(int number);

/* True when the browser now has the buffer. */
static gboolean hand_over(int tab, WPEView *view, WPEBuffer *buffer)
{
    if (!sharing || !WPE_IS_BUFFER_DMA_BUF(buffer))
        return FALSE;
    /* the browser's compositor is not told of the fence: the drawing is waited for here */
    int fence = wpe_buffer_take_rendering_fence(buffer);
    if (fence >= 0) {
        struct pollfd p = { fence, POLLIN, 0 };
        poll(&p, 1, 100);
        close(fence);
    }
    int number = introduce(buffer);
    if (!number)
        return FALSE;
    g_object_set_data(G_OBJECT(buffer), "memrium-view", view);
    g_hash_table_insert(held, GINT_TO_POINTER(number), g_object_ref(buffer));
    note_handed(number);
    printf("dmabuf %d %d\n", tab, number);
    fflush(stdout);
    return TRUE;
}

static int held_of(WPEView *view)
{
    GHashTableIter each;
    gpointer buffer;
    int count = 0;
    g_hash_table_iter_init(&each, held);
    while (g_hash_table_iter_next(&each, NULL, &buffer))
        count += view_of(buffer) == view;
    return count;
}

static void give_back(int number)
{
    WPEBuffer *buffer = g_hash_table_lookup(held, GINT_TO_POINTER(number));
    if (!buffer)
        return;
    WPEView *view = view_of(buffer);
    wpe_view_buffer_released(view, buffer);
    g_hash_table_remove(held, GINT_TO_POINTER(number));
    /* a picture that waited for room goes now */
    Pace *pace = g_object_get_data(G_OBJECT(view), "memrium-pace");
    if (pace && pace->pending)
        g_source_set_ready_time(pace->timer, 0);
}

static gboolean of_view(gpointer number, gpointer buffer, gpointer view)
{
    return view_of(buffer) == view;
}

static gboolean pace_due(gpointer data)
{
    Pace *pace = data;
    WPEBuffer *buffer = pace->pending;
    /* (WebKit draws the next only when told this one was shown) */
    if (sharing && held_of(pace->view) >= HELD_MOST)
        return G_SOURCE_CONTINUE;
    pace->pending = NULL;
    if (!buffer)
        return G_SOURCE_CONTINUE;
    pace->last = g_get_monotonic_time();
    /* `rendered` (engine.c) hands it over while this signals */
    wpe_view_buffer_rendered(pace->view, buffer);
    if (!g_object_get_data(G_OBJECT(buffer), "memrium-kept")) {
        if (pace->idle) {
            wpe_view_buffer_released(pace->view, pace->idle);
            g_object_unref(pace->idle);
        }
        pace->idle = buffer;
    } else {
        g_object_set_data(G_OBJECT(buffer), "memrium-kept", NULL);
        g_object_unref(buffer);
    }
    return G_SOURCE_CONTINUE;
}

static gboolean timer_dispatch(GSource *source, GSourceFunc callback, gpointer data)
{
    g_source_set_ready_time(source, -1);
    return callback(data);
}

static GSourceFuncs timer_funcs = { NULL, NULL, timer_dispatch, NULL, NULL, NULL };

static void pace_free(gpointer data)
{
    Pace *pace = data;
    g_source_destroy(pace->timer);
    g_source_unref(pace->timer);
    g_clear_object(&pace->pending);
    g_clear_object(&pace->idle);
    g_free(pace);
}

static gboolean render_buffer(WPEView *view, WPEBuffer *buffer, const WPERectangle *damage, guint n_damage, GError **error)
{
    Pace *pace = g_object_get_data(G_OBJECT(view), "memrium-pace");
    if (!pace) {
        pace = g_new0(Pace, 1);
        pace->view = view;
        pace->timer = g_source_new(&timer_funcs, sizeof(GSource));
        g_source_set_callback(pace->timer, pace_due, pace, NULL);
        g_source_set_ready_time(pace->timer, -1);
        g_source_attach(pace->timer, NULL);
        g_object_set_data_full(G_OBJECT(view), "memrium-pace", pace, pace_free);
    }
    g_set_object(&pace->pending, buffer);
    /* at most 60 a second */
    g_source_set_ready_time(pace->timer, pace->last + G_USEC_PER_SEC / 60);
    return TRUE;
}

/* Called once, after the first view exists (its class is then known). */
static void take_over_views(WPEView *view)
{
    if (buffers_fd < 0)
        return;
    WPE_VIEW_GET_CLASS(view)->render_buffer = render_buffer;
    tell_formats(view);
}
