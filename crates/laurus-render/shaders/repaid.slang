import shared.beside;
import shared.buffered;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.wire;

static const float MOST_REPAID = 8.0;
static const float MOST_REPAID_AT_FIRST_SIGHT = 2.5;
static const float FRAMES_BEFORE_ALL_IS_REPAID = 16.0;
static const int PIXELS_ALONG_A_WIRE = 2;

[[vk::binding(20, 0)]] Texture2D<float4> scatteredLight;
[[vk::binding(21, 0)]] Texture2D<float4> mirroredLight;
[[vk::binding(22, 0)]] Texture2D<float4> owed;
[[vk::binding(23, 0)]] Texture2D<float4> moments;
[[vk::binding(24, 0)]] RWTexture2D<float4> scatteredNow;
[[vk::binding(25, 0)]] RWTexture2D<float4> mirroredNow;
[[vk::binding(26, 0)]] Texture2D<float4> whole;

float4 cameAndKept(int2 pixel)
{
    return float4(
        whole[pixel].rg,
        luminance(scatteredLight[pixel].rgb),
        luminance(mirroredLight[pixel].rgb));
}

float4 alongTheWire(int2 pixel)
{
    float far = away[pixel];
    float3 place = throughPixel(float2(pixel) + 0.5 - frame.jitter) * far;
    float within = frame.angleOfAPixel * far * float(PIXELS_ALONG_A_WIRE);
    float4 sum = 0.0;
    float together = 0.0;

    for (int y = -PIXELS_ALONG_A_WIRE; y <= PIXELS_ALONG_A_WIRE; y++)
    {
        for (int x = -PIXELS_ALONG_A_WIRE; x <= PIXELS_ALONG_A_WIRE; x++)
        {
            int2 at = pixel + int2(x, y);

            if (any(at < 0) || any(at >= int2(frame.size)) || away[at] <= 0.0)
            {
                continue;
            }

            float3 apart = throughPixel(float2(at) + 0.5 - frame.jitter) * away[at] - place;
            float share = exp(-dot(apart, apart) / (within * within));

            sum += cameAndKept(at) * share;
            together += share;
        }
    }

    return sum / together;
}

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

    bool isWire = isOfAWire(pixel);
    float4 around = isWire ? alongTheWire(pixel) : sum / max(together, LEAST_LIGHT);
    float2 known = isWire ? float2(1.0) : saturate((moments[pixel].zw - 1.0) / FRAMES_BEFORE_ALL_IS_REPAID);
    float2 most = lerp(MOST_REPAID_AT_FIRST_SIGHT, MOST_REPAID, known);
    float2 owing = clamp(around.xy / max(around.zw, LEAST_LIGHT), 1.0 / most, most) - 1.0;
    float2 dimmer = isWire ? float2(1.0) : min(around.zw / max(own, LEAST_LIGHT), 1.0);
    float2 repaid = select(around.zw > LEAST_LIGHT, 1.0 + owing * dimmer, 1.0);

    return !isWire && specular[pixel].a < SMOOTH_AS_A_MIRROR ? float2(repaid.x, 1.0) : repaid;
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

    scatteredNow[pixel] = toTheNearestHalf(float4(scattered.rgb * (repaid.x * whole[pixel].b), scattered.a));
    mirroredNow[pixel] = toTheNearestHalf(float4(mirrored.rgb * repaid.y, mirrored.a));
}
