// The Rust engine's functions, as Swift sees them.
// This must match engine/src/interface.rs, where each function is explained.
#ifndef EMBER_ENGINE_H
#define EMBER_ENGINE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct EmberApp EmberApp;

EmberApp *ember_new(void);
void ember_free(EmberApp *app);

int32_t ember_run(EmberApp *app, const uint8_t *text, size_t length);
int32_t ember_open(EmberApp *app, const uint8_t *text, size_t length, bool is_append);
size_t ember_write(EmberApp *app);
size_t ember_describe_formats(EmberApp *app);
int32_t ember_import_path(EmberApp *app, const uint8_t *path, size_t length,
                          const uint8_t *reader, size_t reader_length);
int32_t ember_read_model(const uint8_t *path, size_t length);
int32_t ember_export(EmberApp *app, const uint8_t *request, size_t length);
size_t ember_exported_count(const EmberApp *app);
size_t ember_exported_name(EmberApp *app, size_t index);
const uint8_t *ember_exported(const EmberApp *app, size_t index);
size_t ember_exported_length(const EmberApp *app, size_t index);
size_t ember_describe(EmberApp *app);
size_t ember_describe_drag(EmberApp *app);
const uint8_t *ember_text(const EmberApp *app);

size_t ember_item_count(const EmberApp *app);
uint32_t ember_item_id(const EmberApp *app, size_t item);
uint32_t ember_item_version(const EmberApp *app, size_t item);
uint32_t ember_item_layout_version(const EmberApp *app, size_t item);
uint32_t ember_item_side(const EmberApp *app, size_t item);
bool ember_item_is_active(const EmberApp *app, size_t item);

void ember_build_item(EmberApp *app, size_t item, uint32_t known_layout_version);
void ember_build_uv(EmberApp *app);
void ember_build_floor(EmberApp *app);
void ember_build_uv_frame(EmberApp *app);
void ember_build_brush_circle(EmberApp *app);
void ember_build_gizmo(EmberApp *app);
const uint8_t *ember_list(const EmberApp *app, uint32_t list);
size_t ember_list_length(const EmberApp *app, uint32_t list);

const float *ember_view_matrix(EmberApp *app, uint32_t view, float aspect, bool depth_starts_at_zero);
const float *ember_view_eye(EmberApp *app, uint32_t view);
const float *ember_axes_on_screen(EmberApp *app);
bool ember_step_camera(EmberApp *app, float seconds);
const float *ember_uv_matrix(EmberApp *app);

void ember_set_view_size(EmberApp *app, float width, float height);
void ember_pointer_down(EmberApp *app, float x, float y, bool is_main_button, uint32_t keys);
bool ember_pointer_move(EmberApp *app, float x, float y, uint32_t keys);
void ember_pointer_up(EmberApp *app);
bool ember_pointer_leave(EmberApp *app);
void ember_orbit(EmberApp *app, float x, float y);
void ember_zoom(EmberApp *app, float factor);
void ember_zoom_at(EmberApp *app, float factor, float x, float y);

void ember_set_uv_view_size(EmberApp *app, float width, float height);
void ember_uv_pointer_down(EmberApp *app, float x, float y, bool is_main_button);
void ember_uv_pointer_move(EmberApp *app, float x, float y);
void ember_uv_pointer_up(EmberApp *app);
void ember_uv_zoom(EmberApp *app, float factor);
void ember_uv_zoom_at(EmberApp *app, float factor, float x, float y);

#endif
