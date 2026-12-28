#ifndef RNOTE_BRIDGE_H
#define RNOTE_BRIDGE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

bool rnote_egui_ios_init(
    void *metal_layer,
    float width_pt,
    float height_pt,
    float scale,
    const char *docs_dir_utf8
);

void rnote_egui_ios_resize(float width_pt, float height_pt, float scale);

uint32_t rnote_egui_ios_render_frame(double timestamp_s);

void rnote_egui_ios_push_stylus_sample(
    uint8_t phase,
    float x,
    float y,
    float pressure,
    float tilt_x,
    float tilt_y,
    double timestamp_s
);

void rnote_egui_ios_push_touch(
    uint64_t touch_id,
    uint8_t phase,
    float x,
    float y,
    float force,
    uint32_t touch_count
);

void rnote_egui_ios_push_text(const char *text_utf8);

void rnote_egui_ios_push_key(uint16_t key_code, bool pressed);

void rnote_egui_ios_push_touch_pan_zoom(
    float pan_dx,
    float pan_dy,
    float zoom_factor,
    float anchor_x,
    float anchor_y
);

bool rnote_egui_ios_open_file_bytes(
    const char *filename_utf8,
    const uint8_t *bytes_ptr,
    size_t bytes_len,
    const char *saved_path_utf8
);

bool rnote_egui_ios_export_active_rnote(uint8_t **out_ptr, size_t *out_len);

void rnote_egui_ios_free_buffer(uint8_t *ptr, size_t len);

size_t rnote_egui_ios_active_filename(uint8_t *buf, size_t cap);

void rnote_egui_ios_set_workspace_dir(const char *dir_utf8);

#endif
