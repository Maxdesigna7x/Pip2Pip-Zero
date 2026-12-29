// Optional PipeWire consumer. All callbacks run on the renderer thread.
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GL/gl.h>
#include <X11/Xlib.h>
#include <drm_fourcc.h>
#include <errno.h>
#include <fcntl.h>
#include <glib-unix.h>
#include <libportal/portal.h>
#include <pipewire/pipewire.h>
#include <spa/param/buffers.h>
#include <spa/param/video/format-utils.h>
#include <stdio.h>
#include <unistd.h>
#include <xf86drm.h>

struct source {
  EGLDisplay display;
  EGLSurface surface;
  EGLContext context;
  struct pw_loop *loop;
  struct pw_stream *stream;
  struct pw_context *pwctx;
  struct pw_core *core;
  struct spa_hook listener;
  XdpSession *session;
  struct pw_buffer *current, *pending;
  struct spa_video_info_raw info;
  int failed, drm;
  void (*bind_image)(GLenum, void *);
};
// Only request a single window. The portal owns the decision and no grant is
// saved.
struct request {
  XdpSession *session;
  GCancellable *cancel;
  gboolean done, started;
};
static void started(GObject *o, GAsyncResult *result, gpointer data) {
  struct request *r = data;
  r->started = xdp_session_start_finish(r->session, result, NULL);
  r->done = TRUE;
}
static void created(GObject *o, GAsyncResult *result, gpointer data) {
  struct request *r = data;
  r->session =
      xdp_portal_create_screencast_session_finish(XDP_PORTAL(o), result, NULL);
  if (r->session)
    xdp_session_start(r->session, NULL, r->cancel, started, r);
  else
    r->done = TRUE;
}
static gboolean cancel_request(gpointer data) {
  g_cancellable_cancel(data);
  return G_SOURCE_REMOVE;
}
static gboolean disconnected(gint fd, GIOCondition condition, gpointer data) {
  return cancel_request(data);
}
static int choose(struct source *s, uint32_t *node) {
  g_autoptr(XdpPortal) portal = xdp_portal_new();
  if (!portal)
    return -1;
  g_autoptr(GCancellable) cancel = g_cancellable_new();
  struct request r = {.cancel = cancel};
  xdp_portal_create_screencast_session(
      portal, XDP_OUTPUT_WINDOW, XDP_SCREENCAST_FLAG_NONE,
      XDP_CURSOR_MODE_HIDDEN, XDP_PERSIST_MODE_NONE, NULL, cancel, created, &r);
  guint timer = g_timeout_add_seconds(90, cancel_request, cancel);
  guint watch = g_unix_fd_add(0, G_IO_HUP | G_IO_ERR, disconnected, cancel);
  while (!r.done)
    g_main_context_iteration(NULL, TRUE);
  if (g_main_context_find_source_by_id(NULL, timer))
    g_source_remove(timer);
  if (g_main_context_find_source_by_id(NULL, watch))
    g_source_remove(watch);
  s->session = r.session;
  if (!r.started || g_cancellable_is_cancelled(cancel))
    return -1;
  g_autoptr(GVariant) streams = xdp_session_get_streams(r.session);
  if (!streams || g_variant_n_children(streams) != 1)
    return -1;
  g_autoptr(GVariant) entry = g_variant_get_child_value(streams, 0);
  g_variant_get_child(entry, 0, "u", node);
  if (!*node || *node == PW_ID_ANY)
    return -1;
  return xdp_session_open_pipewire_remote(r.session);
}
static void state(void *arg, enum pw_stream_state old,
                  enum pw_stream_state next, const char *err) {
  struct source *s = arg;
  if (next == PW_STREAM_STATE_ERROR || next == PW_STREAM_STATE_UNCONNECTED) {
    fprintf(stderr, "PipeWire: %s\n", err ? err : "disconnected");
    s->failed = 1;
  }
}
static void format(void *arg, uint32_t id, const struct spa_pod *param) {
  struct source *s = arg;
  if (!param || id != SPA_PARAM_Format)
    return;
  struct spa_video_info_raw *f = &s->info;
  if (spa_format_video_raw_parse(param, f) < 0 ||
      !(f->flags & SPA_VIDEO_FLAG_MODIFIER) ||
      (f->format != SPA_VIDEO_FORMAT_BGRx &&
       f->format != SPA_VIDEO_FORMAT_BGRA) ||
      f->size.width > 8192 || f->size.height > 8192 || !f->size.width ||
      !f->size.height) {
    s->failed = 1;
    return;
  }
  if (f->flags & SPA_VIDEO_FLAG_MODIFIER_FIXATION_REQUIRED)
    return;
  fprintf(stderr, "DMA-BUF %ux%u mod=%016lx\n", f->size.width, f->size.height,
          (unsigned long)f->modifier);
  uint8_t buf[1024];
  struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buf, sizeof buf);
  const struct spa_pod *p = spa_pod_builder_add_object(
      &b, SPA_TYPE_OBJECT_ParamBuffers, SPA_PARAM_Buffers,
      SPA_PARAM_BUFFERS_metaType, SPA_POD_Int(1 << SPA_META_SyncTimeline),
      SPA_PARAM_BUFFERS_blocks, SPA_POD_Int(3), SPA_PARAM_BUFFERS_buffers,
      SPA_POD_CHOICE_RANGE_Int(8, 2, 32), SPA_PARAM_BUFFERS_dataType,
      SPA_POD_CHOICE_FLAGS_Int(1 << SPA_DATA_DmaBuf));
  const struct spa_pod *meta = spa_pod_builder_add_object(
      &b, SPA_TYPE_OBJECT_ParamMeta, SPA_PARAM_Meta, SPA_PARAM_META_type,
      SPA_POD_Id(SPA_META_SyncTimeline), SPA_PARAM_META_size,
      SPA_POD_Int(sizeof(struct spa_meta_sync_timeline)),
      SPA_PARAM_META_features,
      SPA_POD_Int(SPA_META_FEATURE_SYNC_TIMELINE_RELEASE));
  const struct spa_pod *params[] = {p, meta};
  if (pw_stream_update_params(s->stream, params, 2) < 0)
    s->failed = 1;
}
// One packed RGB plane plus two DRM timeline descriptors. Do not read
// until the producer signals acquire. Only signal release once GL is done.
static int sync_point(struct source *s, struct pw_buffer *b, int release) {
  struct spa_buffer *buf = b->buffer;
  struct spa_meta_sync_timeline *m =
      spa_buffer_find_meta_data(buf, SPA_META_SyncTimeline, sizeof(*m));
  if (!m)
    return -1;

  if (buf->n_datas != 3 || buf->datas[1 + release].type != SPA_DATA_SyncObj)
    return -1;
  uint32_t h;
  if (drmSyncobjFDToHandle(s->drm, buf->datas[1 + release].fd, &h))
    return -1;
  int rc;
  if (release) {
    rc = drmSyncobjTimelineSignal(s->drm, &h, &m->release_point, 1);
    if (!rc)
      m->flags &= ~SPA_META_SYNC_TIMELINE_UNSCHEDULED_RELEASE;
  } else {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    rc = drmSyncobjTimelineWait(s->drm, &h, &m->acquire_point, 1,
                                now.tv_sec * 1000000000LL + now.tv_nsec +
                                    100000000,
                                DRM_SYNCOBJ_WAIT_FLAGS_WAIT_FOR_SUBMIT, NULL);
  }
  drmSyncobjDestroy(s->drm, h);
  return rc;
}
static void recycle(struct source *s, struct pw_buffer *b) {
  if (sync_point(s, b, 1))
    s->failed = 1;
  pw_stream_queue_buffer(s->stream, b);
}
static void process(void *arg) {
  struct source *s = arg;
  struct pw_buffer *buf;
  while ((buf = pw_stream_dequeue_buffer(s->stream))) {
    if (s->pending) {
      if (sync_point(s, s->pending, 0))
        s->failed = 1;
      else
        recycle(s, s->pending);
    }
    s->pending = buf;
  }
}
// A producer may remove buffers during renegotiation or disconnect.
static void remove_buffer(void *arg, struct pw_buffer *b) {
  struct source *s = arg;
  if (s->pending == b)
    s->pending = NULL;
  if (s->current == b) {
    glFinish();
    s->current = NULL;
    s->failed = 1;
  }
}
static const struct pw_stream_events events = {.version =
                                                   PW_VERSION_STREAM_EVENTS,
                                               .state_changed = state,
                                               .param_changed = format,
                                               .remove_buffer = remove_buffer,
                                               .process = process};

void source_close(struct source *s) {
  if (!s)
    return;
  if (s->current) {
    glFinish();
    recycle(s, s->current);
    s->current = NULL;
  }
  if (s->pending) {
    if (!sync_point(s, s->pending, 0))
      recycle(s, s->pending);
    s->pending = NULL;
  }
  if (s->context) {
    glFinish();
    eglMakeCurrent(s->display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
    eglDestroyContext(s->display, s->context);
  }
  if (s->surface)
    eglDestroySurface(s->display, s->surface);
  if (s->display)
    eglTerminate(s->display);
  if (s->stream)
    pw_stream_destroy(s->stream);
  if (s->core)
    pw_core_disconnect(s->core);
  if (s->pwctx)
    pw_context_destroy(s->pwctx);
  if (s->session) {
    xdp_session_close(s->session);
    g_object_unref(s->session);
  }
  if (s->loop) {
    pw_loop_leave(s->loop);
    pw_loop_destroy(s->loop);
  }
  if (s->drm >= 0)
    close(s->drm);
  free(s);
}
void *source_open(Display *x, Window win, uint32_t node) {
  struct source *s = calloc(1, sizeof *s);
  if (!s)
    return NULL;
  s->drm = -1;
  EGLDisplay d = s->display =
      eglGetPlatformDisplay(EGL_PLATFORM_X11_EXT, x, NULL);
  EGLint attrs[] = {EGL_SURFACE_TYPE, EGL_WINDOW_BIT, EGL_RENDERABLE_TYPE,
                    EGL_OPENGL_BIT, EGL_NONE};
  EGLConfig configs[256], config = NULL;
  EGLint count = 0;
  XWindowAttributes wa;
  if (!XGetWindowAttributes(x, win, &wa) || !eglInitialize(d, NULL, NULL) ||
      !eglBindAPI(EGL_OPENGL_API) ||
      !eglChooseConfig(d, attrs, configs, 256, &count))
    goto fail;
  for (int i = 0; i < count; i++) {
    EGLint visual;
    if (eglGetConfigAttrib(d, configs[i], EGL_NATIVE_VISUAL_ID, &visual) &&
        visual == XVisualIDFromVisual(wa.visual)) {
      config = configs[i];
      break;
    }
  }
  if (!config)
    goto fail;
  s->surface = eglCreateWindowSurface(d, config, win, NULL);
  s->context = eglCreateContext(d, config, NULL, NULL);
  if (!s->context || !s->surface ||
      !eglMakeCurrent(d, s->surface, s->surface, s->context))
    goto fail;
  eglSwapInterval(d, 0);
  s->bind_image = (void *)eglGetProcAddress("glEGLImageTargetTexture2DOES");
  PFNEGLQUERYDMABUFMODIFIERSEXTPROC query =
      (void *)eglGetProcAddress("eglQueryDmaBufModifiersEXT");
  if (!s->bind_image || !query ||
      !strstr(eglQueryString(d, EGL_EXTENSIONS),
              "EGL_EXT_image_dma_buf_import_modifiers"))
    goto fail;
  PFNEGLQUERYDISPLAYATTRIBEXTPROC getdev =
      (void *)eglGetProcAddress("eglQueryDisplayAttribEXT");
  PFNEGLQUERYDEVICESTRINGEXTPROC getpath =
      (void *)eglGetProcAddress("eglQueryDeviceStringEXT");
  EGLAttrib dev;
  if (getdev && getpath && getdev(d, EGL_DEVICE_EXT, &dev)) {
    const char *path = getpath((EGLDeviceEXT)dev, EGL_DRM_RENDER_NODE_FILE_EXT);
    if (path)
      s->drm = open(path, O_RDWR | O_CLOEXEC);
  }
  if (s->drm < 0)
    goto fail;
  pw_init(NULL, NULL);
  s->loop = pw_loop_new(NULL);
  if (!s->loop)
    goto fail;
  pw_loop_enter(s->loop);
  s->pwctx = pw_context_new(s->loop, NULL, 0);
  if (!s->pwctx)
    goto fail;
  if (node == 0) {
    int remote = choose(s, &node);
    if (remote < 0)
      goto fail;
    s->core = pw_context_connect_fd(s->pwctx, remote, NULL, 0);
  } else
    s->core = pw_context_connect(s->pwctx, NULL, 0);
  if (!s->core)
    goto fail;
  s->stream =
      pw_stream_new(s->core, "Pip2Pip Zero",
                    pw_properties_new(PW_KEY_MEDIA_TYPE, "Video",
                                      PW_KEY_MEDIA_CATEGORY, "Capture", NULL));
  if (!s->stream)
    goto fail;
  pw_stream_add_listener(s->stream, &s->listener, &events, s);
  uint8_t buf[8192];
  struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buf, sizeof buf);
  const struct spa_pod *params[2];
  int n = 0;
  for (int a = 0; a < 2; a++) {
    EGLuint64KHR mods[128];
    EGLBoolean external[128];
    EGLint nm = 0;
    if (!query(d, a ? DRM_FORMAT_ARGB8888 : DRM_FORMAT_XRGB8888, 128, mods,
               external, &nm) ||
        !nm)
      continue;
    struct spa_pod_frame obj, choice;
    spa_pod_builder_push_object(&b, &obj, SPA_TYPE_OBJECT_Format,
                                SPA_PARAM_EnumFormat);
    spa_pod_builder_add(
        &b, SPA_FORMAT_mediaType, SPA_POD_Id(SPA_MEDIA_TYPE_video),
        SPA_FORMAT_mediaSubtype, SPA_POD_Id(SPA_MEDIA_SUBTYPE_raw),
        SPA_FORMAT_VIDEO_format,
        SPA_POD_Id(a ? SPA_VIDEO_FORMAT_BGRA : SPA_VIDEO_FORMAT_BGRx), 0);
    spa_pod_builder_prop(&b, SPA_FORMAT_VIDEO_modifier,
                         SPA_POD_PROP_FLAG_MANDATORY |
                             SPA_POD_PROP_FLAG_DONT_FIXATE);
    spa_pod_builder_push_choice(&b, &choice, SPA_CHOICE_Enum, 0);
    int offered = 0;
    for (int i = 0; i < nm; i++)
      if (!external[i]) {
        if (!offered++)
          spa_pod_builder_long(&b, mods[i]);
        spa_pod_builder_long(&b, mods[i]);
      }
    spa_pod_builder_pop(&b, &choice);
    spa_pod_builder_add(
        &b, SPA_FORMAT_VIDEO_size,
        SPA_POD_CHOICE_RANGE_Rectangle(&SPA_RECTANGLE(1920, 1080),
                                       &SPA_RECTANGLE(1, 1),
                                       &SPA_RECTANGLE(8192, 8192)),
        SPA_FORMAT_VIDEO_framerate, SPA_POD_Fraction(&SPA_FRACTION(0, 1)),
        SPA_FORMAT_VIDEO_maxFramerate,
        SPA_POD_CHOICE_RANGE_Fraction(&SPA_FRACTION(60, 1), &SPA_FRACTION(0, 1),
                                      &SPA_FRACTION(60, 1)),
        0);
    const struct spa_pod *p = spa_pod_builder_pop(&b, &obj);
    if (offered && p)
      params[n++] = p;
  }
  if (!n || pw_stream_connect(s->stream, PW_DIRECTION_INPUT, node,
                              PW_STREAM_FLAG_AUTOCONNECT |
                                  PW_STREAM_FLAG_DONT_RECONNECT,
                              params, n) < 0)
    goto fail;
  return s;
fail:
  fprintf(stderr, "PipeWire/EGL unavailable (%x)\n", eglGetError());
  source_close(s);
  return NULL;
}
int source_fd(struct source *s) { return pw_loop_get_fd(s->loop); }
int source_swap(struct source *s) {
  return eglSwapBuffers(s->display, s->surface);
}
int source_next(struct source *s, int *w, int *h) {
  int ret = pw_loop_iterate(s->loop, 0);
  if ((ret < 0 && ret != -EINTR) || s->failed)
    return -1;
  if (!s->pending)
    return 0;
  struct spa_buffer *buf = s->pending->buffer;
  if (!buf->n_datas || buf->datas[0].type != SPA_DATA_DmaBuf)
    return -1;
  if (sync_point(s, s->pending, 0)) {
    perror("acquire");
    return -1;
  }
  struct spa_data *data = buf->datas;
  if (!data->chunk || data->chunk->stride <= 0)
    return -1;
  if (data->chunk->flags & SPA_CHUNK_FLAG_CORRUPTED) {
    recycle(s, s->pending);
    s->pending = NULL;
    return 0;
  }
  struct spa_video_info_raw f = s->info;
  *w = f.size.width;
  *h = f.size.height;
  EGLAttrib attrs[] = {EGL_WIDTH,
                       *w,
                       EGL_HEIGHT,
                       *h,
                       EGL_LINUX_DRM_FOURCC_EXT,
                       f.format == SPA_VIDEO_FORMAT_BGRA ? DRM_FORMAT_ARGB8888
                                                         : DRM_FORMAT_XRGB8888,
                       EGL_DMA_BUF_PLANE0_FD_EXT,
                       data->fd,
                       EGL_DMA_BUF_PLANE0_OFFSET_EXT,
                       data->chunk->offset,
                       EGL_DMA_BUF_PLANE0_PITCH_EXT,
                       data->chunk->stride,
                       EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT,
                       (uint32_t)f.modifier,
                       EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT,
                       f.modifier >> 32,
                       EGL_NONE};
  EGLImage img = eglCreateImage(s->display, EGL_NO_CONTEXT,
                                EGL_LINUX_DMA_BUF_EXT, NULL, attrs);
  if (!img) {
    fprintf(stderr, "EGL import %x\n", eglGetError());
    return -1;
  }
  if (s->current) {
    glFinish();
    recycle(s, s->current);
  }
  s->current = s->pending;
  s->pending = NULL;
  s->bind_image(GL_TEXTURE_2D, img);
  eglDestroyImage(s->display, img);
  int e = glGetError();
  if (e) {
    fprintf(stderr, "GL import %x\n", e);
    return -1;
  }
  return 1;
}
