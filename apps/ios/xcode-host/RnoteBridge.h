#ifndef RNOTE_BRIDGE_H
#define RNOTE_BRIDGE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

void rnote_egui_ios_init(void *metal_view);

void rnote_egui_ios_push_stylus_sample(
    uint8_t phase,
    float x,
    float y,
    float pressure,
    float tilt_x,
    float tilt_y,
    double timestamp_s
);

void rnote_egui_ios_push_touch_pan_zoom(
    float pan_dx,
    float pan_dy,
    float zoom_factor,
    float anchor_x,
    float anchor_y
);

#endif
