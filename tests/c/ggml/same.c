/* The program of src/main.grz, in C. */
#include <ggml-cpu.h>
#include <ggml.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>

enum { INPUTS = 64, OUTPUTS = 8, BATCH = 2 };

static void fill(float *values, size_t len, uint32_t state) {
    for (size_t i = 0; i < len; i++) {
        state = state * 1664525u + 1013904223u;
        values[i] = (float)(state >> 16) / 65536.0f - 0.5f;
    }
}

static struct ggml_tensor *tensor(struct ggml_context *ctx, const float *values, size_t len, size_t columns) {
    struct ggml_tensor *t = ggml_new_tensor_2d(ctx, GGML_TYPE_F32, (int64_t)columns, (int64_t)(len / columns));
    memcpy(ggml_get_data(t), values, len * sizeof *values);
    return t;
}

int main(void) {
    static float weights[INPUTS * OUTPUTS], inputs[INPUTS * BATCH], biases[OUTPUTS];
    fill(weights, INPUTS * OUTPUTS, 1);
    fill(inputs, INPUTS * BATCH, 2);
    fill(biases, OUTPUTS, 3);

    struct ggml_context *ctx = ggml_init((struct ggml_init_params){.mem_size = 16 << 20});
    struct ggml_tensor *w = tensor(ctx, weights, INPUTS * OUTPUTS, INPUTS);
    struct ggml_tensor *x = tensor(ctx, inputs, INPUTS * BATCH, INPUTS);
    struct ggml_tensor *b = tensor(ctx, biases, OUTPUTS, OUTPUTS);
    struct ggml_tensor *y = ggml_soft_max(ctx, ggml_add(ctx, ggml_mul_mat(ctx, w, x), b));

    struct ggml_cgraph *graph = ggml_new_graph(ctx);
    ggml_build_forward_expand(graph, y);
    if (ggml_graph_compute_with_ctx(ctx, graph, 2) != GGML_STATUS_SUCCESS) return 1;

    const float *out = ggml_get_data(y);
    for (int i = 0; i < OUTPUTS * BATCH; i++) {
        uint32_t bits;
        memcpy(&bits, &out[i], sizeof bits);
        printf("%" PRIx32 "\n", bits);
    }
    ggml_free(ctx);
    return 0;
}
