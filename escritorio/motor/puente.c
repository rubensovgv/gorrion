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

void *gorrion_whisper_abrir(const char *ruta) {
    struct whisper_context_params c = whisper_context_default_params();
    c.use_gpu = false;
    c.flash_attn = true;
    return whisper_init_from_file_with_params(ruta, c);
}

void gorrion_whisper_cerrar(void *ctx) { whisper_free(ctx); }

int gorrion_whisper(void *ctx, const float *x, int n, const char *idioma, const char *pista,
                    float temperatura, int hilos, gorrion_corte corte, void *datos) {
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
    return whisper_full(ctx, p, x, n);
}

int gorrion_whisper_tramos(void *ctx) { return whisper_full_n_segments(ctx); }

const char *gorrion_whisper_texto(void *ctx, int i) { return whisper_full_get_segment_text(ctx, i); }

void gorrion_whisper_tramo(void *ctx, int i, long long *t0, long long *t1, float *media, float *silencio) {
    int n = whisper_full_n_tokens(ctx, i);
    float suma = 0;
    for (int k = 0; k < n; k++) suma += whisper_full_get_token_data(ctx, i, k).plog;
    *t0 = whisper_full_get_segment_t0(ctx, i);
    *t1 = whisper_full_get_segment_t1(ctx, i);
    *media = suma / (float)(n > 0 ? n : 1);
    *silencio = whisper_full_get_segment_no_speech_prob(ctx, i);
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
