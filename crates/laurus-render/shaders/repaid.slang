import shared.beside;
import shared.buffered;
import shared.scattering;
import shared.shape;
import shared.viewed;

static const float MOST_REPAID = 8.0;
static const float MOST_REPAID_AT_FIRST_SIGHT = 2.5;
static const float FRAMES_BEFORE_ALL_IS_REPAID = 16.0;

[[vk::binding(20, 0)]] Texture2D<float4> scatteredLight;
[[vk::binding(21, 0)]] Texture2D<float4> mirroredLight;
[[vk::binding(22, 0)]] Texture2D<float4> owed;
[[vk::binding(23, 0)]] Texture2D<float4> moments;
[[vk::binding(24, 0)]] RWTexture2D<float4> scatteredNow;
[[vk::binding(25, 0)]] RWTexture2D<float4> mirroredNow;
[[vk::binding(26, 0)]] Texture2D<float4> whole;

float2 repaidAt(int2 pixel, float2 own)
{
    Beside beside = Beside.at(pixel, 2.0);
    int2 blocks = (int2(frame.size) + 1) / 2;
    float4 sum = 0.0;
    float together = 0.0;

    for (int y = 0; y <= 1; y++)
    {
        for (int x = 0; x <= 1; x++)
        {
            int2 block = min(pixel / 2 + int2(x, y) * (pixel & 1), blocks - 1);
            Heard heard = beside.hears(standsFor(block), owed[block], own);

            sum += heard.cameAndKept;
            together += heard.share;
        }
    }

    float4 around = sum / max(together, LEAST_LIGHT);
    float2 known = saturate((moments[pixel].zw - 1.0) / FRAMES_BEFORE_ALL_IS_REPAID);
    float2 most = lerp(MOST_REPAID_AT_FIRST_SIGHT, MOST_REPAID, known);
    float2 owing = clamp(around.xy / max(around.zw, LEAST_LIGHT), 1.0 / most, most) - 1.0;
    float2 dimmer = min(around.zw / max(own, LEAST_LIGHT), 1.0);

    return select(around.zw > LEAST_LIGHT, 1.0 + owing * dimmer, 1.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    float4 scattered = scatteredLight[pixel];
    float4 mirrored = mirroredLight[pixel];
    float2 own = float2(luminance(scattered.rgb), luminance(mirrored.rgb));
    float2 repaid = away[pixel] > 0.0 ? repaidAt(int2(pixel), own) : float2(1.0);

    if (specular[pixel].a < SMOOTH_AS_A_MIRROR)
    {
        repaid.y = 1.0;
    }

    scatteredNow[pixel] = toTheNearestHalf(float4(scattered.rgb * (repaid.x * whole[pixel].b), scattered.a));
    mirroredNow[pixel] = toTheNearestHalf(float4(mirrored.rgb * repaid.y, mirrored.a));
}
