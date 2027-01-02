#include <stdlib.h>
#include <string.h>

#include "ggml-backend.h"
#include "parakeet.h"
#include "whisper.h"

typedef bool (*gorrion_corte)(void *);

static void callar(enum ggml_log_level nivel, const char *texto, void *datos) {
    (void)nivel;
    (void)texto;
    (void)datos;
}

int gorrion_iniciar(const char *carpeta) {
    whisper_log_set(callar, NULL);
    parakeet_log_set(callar, NULL);
    ggml_log_set(callar, NULL);
    ggml_backend_load_all_from_path(carpeta);
    return (int)ggml_backend_dev_count();
}

const char *gorrion_procesador(void) {
    ggml_backend_dev_t cpu = ggml_backend_dev_by_type(GGML_BACKEND_DEVICE_TYPE_CPU);
    return cpu ? ggml_backend_dev_description(cpu) : "";
}

struct gorrion_whisper_ctx {
    struct whisper_context *ctx;
    struct whisper_state *st;
};

void *gorrion_whisper_abrir(const char *ruta) {
    struct whisper_context_params c = whisper_context_default_params();
    c.use_gpu = false;
    c.flash_attn = true;
    struct whisper_context *ctx = whisper_init_from_file_with_params_no_state(ruta, c);
    if (!ctx) return NULL;
    struct gorrion_whisper_ctx *w = calloc(1, sizeof(*w));
    if (!w) {
        whisper_free(ctx);
        return NULL;
    }
    w->ctx = ctx;
    return w;
}

void gorrion_whisper_soltar(void *p) {
    struct gorrion_whisper_ctx *w = p;
    if (!w || !w->st) return;
    whisper_free_state(w->st);
    w->st = NULL;
}

void gorrion_whisper_cerrar(void *p) {
    struct gorrion_whisper_ctx *w = p;
    if (!w) return;
    gorrion_whisper_soltar(w);
    whisper_free(w->ctx);
    free(w);
}

int gorrion_whisper(void *ctx, const float *x, int n, const char *idioma, const char *pista,
                    float temperatura, int hilos, gorrion_corte corte, void *datos) {
    struct gorrion_whisper_ctx *w = ctx;
    if (!w) return -1;
    gorrion_whisper_soltar(w);
    w->st = whisper_init_state(w->ctx);
    if (!w->st) return -1;
    struct whisper_full_params p = whisper_full_default_params(WHISPER_SAMPLING_GREEDY);
    p.print_progress = false;
    p.print_realtime = false;
    p.print_timestamps = false;
    p.print_special = false;
    p.no_context = true;
    p.temperature = temperatura;
    p.temperature_inc = 0.2f;
    p.n_threads = hilos;
    p.language = idioma;
    p.initial_prompt = pista;
    p.abort_callback = corte;
    p.abort_callback_user_data = datos;
    int r = whisper_full_with_state(w->ctx, w->st, p, x, n);
    if (r != 0) gorrion_whisper_soltar(w);
    return r;
}

int gorrion_whisper_tramos(void *ctx) {
    struct gorrion_whisper_ctx *w = ctx;
    return (w && w->st) ? whisper_full_n_segments_from_state(w->st) : 0;
}

const char *gorrion_whisper_texto(void *ctx, int i) {
    struct gorrion_whisper_ctx *w = ctx;
    return (w && w->st) ? whisper_full_get_segment_text_from_state(w->st, i) : "";
}

void gorrion_whisper_tramo(void *ctx, int i, long long *t0, long long *t1, float *media, float *silencio) {
    struct gorrion_whisper_ctx *w = ctx;
    if (!w || !w->st) {
        *t0 = 0;
        *t1 = 0;
        *media = 0;
        *silencio = 0;
        return;
    }
    int n = whisper_full_n_tokens_from_state(w->st, i);
    float suma = 0;
    for (int k = 0; k < n; k++) suma += whisper_full_get_token_data_from_state(w->st, i, k).plog;
    *t0 = whisper_full_get_segment_t0_from_state(w->st, i);
    *t1 = whisper_full_get_segment_t1_from_state(w->st, i);
    *media = suma / (float)(n > 0 ? n : 1);
    *silencio = whisper_full_get_segment_no_speech_prob_from_state(w->st, i);
}

void *gorrion_parakeet_abrir(const char *ruta) {
    struct parakeet_context_params c = parakeet_context_default_params();
    c.use_gpu = false;
    return parakeet_init_from_file_with_params(ruta, c);
}

void gorrion_parakeet_cerrar(void *ctx) { parakeet_free(ctx); }

int gorrion_parakeet(void *ctx, const float *x, int n, int hilos, gorrion_corte corte, void *datos) {
    struct parakeet_full_params p = parakeet_full_default_params(PARAKEET_SAMPLING_GREEDY);
    p.n_threads = hilos;
    p.no_context = true;
    p.abort_callback = corte;
    p.abort_callback_user_data = datos;
    return parakeet_full(ctx, p, x, n);
}

int gorrion_parakeet_tramos(void *ctx) { return parakeet_full_n_segments(ctx); }

const char *gorrion_parakeet_texto(void *ctx, int i) { return parakeet_full_get_segment_text(ctx, i); }

void *gorrion_voz_abrir(const char *ruta) {
    struct whisper_vad_context_params c = whisper_vad_default_context_params();
    c.use_gpu = false;
    c.n_threads = 1;
    return whisper_vad_init_from_file_with_params(ruta, c);
}

void gorrion_voz_cerrar(void *ctx) { whisper_vad_free(ctx); }

int gorrion_voz(void *ctx, const float *x, int n) {
    return whisper_vad_detect_speech(ctx, x, n) ? whisper_vad_n_probs(ctx) : -1;
}

const float *gorrion_voz_valores(void *ctx) { return whisper_vad_probs(ctx); }
