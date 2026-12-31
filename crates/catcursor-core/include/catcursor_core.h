#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define CATCURSOR_ABI_VERSION 2u

typedef struct CatEngine CatEngine;

typedef struct CatPrim {
    float a[4];
    float b[4];
    float sh[4];
    float up[4];
    float info[4];
} CatPrim;

typedef struct CatUniforms {
    float view[4];
    float head_c[4];
    float head_f[4];
    float head_l[4];
    float head_u[4];
    float fur[4];
    float fur2[4];
    float eye[4];
    float pupil[4];
    float outline[4];
    float line[4];
    float inner[4];
    float acc[4];
    float p1[4];
    float p2[4];
    float p3[4];
} CatUniforms;

typedef struct CatSpark {
    float ab[4];
    float color[4];
    float shape[4];
} CatSpark;

typedef struct CatMouseInput {
    double screen_x;
    double screen_y;
    uint8_t left;
    uint8_t right;
    uint8_t other;
    uint8_t busy;
    uint8_t small;
    uint8_t typed;
    uint8_t dragging_window;
    uint8_t window_event; // 0=none, 1=maximized, 2=restored, 3=minimized, 4=unminimized
    int32_t left_clicks;
    int32_t right_clicks;
    int32_t other_clicks;
    double scroll;
    uint8_t has_volume;
    uint8_t _pad2[3];
    float volume;
} CatMouseInput;

typedef struct CatConfig {
    double size_percent;
    double opacity;
    uint8_t hide_pointer; // 0 = off, 1 = smart (arrow only), 2 = always
    uint8_t show_dot;
    uint8_t hide_typing;
    uint8_t allow_sleep;
    uint32_t toy;
} CatConfig;

typedef struct CatToySpot {
    float x;
    float y;
    float shadow_x;
    float shadow_y;
    float far;
    float turn;
    uint8_t back;
    uint8_t behind_cat;
    uint8_t _pad[2];
    float show;
    uint32_t toy_id;
    float time;
} CatToySpot;

typedef struct CatYarnState {
    uint8_t present;
    uint8_t moving;
    uint8_t grabbed;
    uint8_t _pad;
    double x;
    double y;
    double spin;
} CatYarnState;

typedef struct CatMonitorRect {
    double x;
    double y;
    double width;
    double height;
    float scale;
    uint32_t _pad;
} CatMonitorRect;

typedef struct CatWindowRect {
    double x;
    double y;
    double width;
    double height;
    uint8_t focused;
    uint8_t _pad[7];
} CatWindowRect;

typedef struct CatStickerTransform {
    float x;
    float y;
    float rot;
    float sx;
    float sy;
    float shadow_sx;
    uint8_t spin_center;
    uint8_t _pad[3];
} CatStickerTransform;

typedef struct CatFrameOut {
    double quad_left;
    double quad_top;
    double quad_width;
    double quad_height;
    float scale;
    float alpha;
    uint8_t show_dot;
    uint8_t is_picture;
    uint8_t fx_active;
    uint8_t _pad;
    uint32_t act;
    int32_t cue;
    uint32_t animal;
    float head_x;
    float head_y;
    float ear_top_y;
    float paw_x;
    float paw_y;
    float anim_t;
    float anim_heading;
    float anim_loudness;
    float accent_rgba[4];
    float canvas_bounds[4];
    float spark_bounds[4];
    float dirty_rect[4];
    uint32_t prim_count;
    uint32_t spark_count;
    uint32_t want_fps;
} CatFrameOut;

uint32_t cat_engine_abi_version(void);
CatEngine *cat_engine_new(void);
void cat_engine_free(CatEngine *engine);
void cat_engine_jump(CatEngine *engine, double screen_x, double screen_y);
void cat_engine_set_config(CatEngine *engine, CatConfig cfg);
void cat_engine_set_max_fps(CatEngine *engine, uint32_t max_fps);
void cat_engine_set_input_dpi_scale(CatEngine *engine, double scale);
void cat_engine_set_reduced_motion(CatEngine *engine, uint8_t enabled);
void cat_engine_set_monitors(CatEngine *engine, const CatMonitorRect *monitors, size_t count);
void cat_engine_set_windows(CatEngine *engine, const CatWindowRect *windows, size_t count);
uint32_t cat_engine_style_count(const CatEngine *engine);
size_t cat_engine_get_builtin_json(const CatEngine *engine, uint32_t idx, char *buf, size_t buf_len);
size_t cat_engine_get_style_json(const CatEngine *engine, char *buf, size_t buf_len);
size_t cat_engine_random_style_json(CatEngine *engine, char *buf, size_t buf_len);
void cat_engine_set_style_index(CatEngine *engine, uint32_t idx);
uint8_t cat_engine_set_style_by_id(CatEngine *engine, const char *id);
uint8_t cat_engine_set_style_json(CatEngine *engine, const char *json);
void cat_engine_set_preview_mode(CatEngine *engine, uint8_t enabled);
void cat_engine_preview_turn(CatEngine *engine, float delta_rad);
void cat_engine_preview_act(CatEngine *engine, uint32_t act_id);
CatFrameOut cat_engine_step(CatEngine *engine, double dt, CatMouseInput input);
const CatUniforms *cat_engine_uniforms(const CatEngine *engine);
const CatPrim *cat_engine_prims(const CatEngine *engine);
const CatSpark *cat_engine_sparks(const CatEngine *engine);
CatToySpot cat_engine_toy_spot(const CatEngine *engine);
CatStickerTransform cat_engine_sticker(const CatEngine *engine);

void cat_engine_yarn_toss(CatEngine *engine, double px, double py, double left, double top, double right, double bottom);
void cat_engine_yarn_remove(CatEngine *engine);
void cat_engine_yarn_set_bounds(CatEngine *engine, double left, double top, double right, double bottom);
uint8_t cat_engine_yarn_hit_test(const CatEngine *engine, double px, double py);
void cat_engine_yarn_grab(CatEngine *engine);
CatYarnState cat_engine_yarn_state(const CatEngine *engine);

#ifdef __cplusplus
}
#endif
