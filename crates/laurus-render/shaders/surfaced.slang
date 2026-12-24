import shared.buffered;
import shared.filled;
import shared.scattering;
import shared.shape;
import shared.things;
import shared.viewed;
import shared.world;

static const int PIXELS_OF_HALF_A_PATCH = 2;
static const int PIXELS_ACROSS = 2 * PIXELS_OF_HALF_A_PATCH + 1;
static const float SHARE_OF_THE_WAY_ALIKE = 0.4;
static const float LEAST_ALIKE = 1e-6;

[[vk::binding(20, 0)]] RWTexture2D<float4> light;
[[vk::binding(22, 0)]] Texture2D<float4> lit;
[[vk::binding(23, 0)]] Texture2D<float4> risen;

float3 surfacedAt(uint2 pixel, float far)
{
    Surface surface = surfaceAt(pixel, throughPixel(float2(pixel) + 0.5 - frame.jitter) * far);
    Seeping seeping = Seeping.of(surface.seeps);
    uint instance = instanceSeenAt(pixel);
    float3 alike = seeping.metres * SHARE_OF_THE_WAY_ALIKE;
    float3 sum = 0.0;
    float3 together = 0.0;

    for (int tap = 0; tap < PIXELS_ACROSS * PIXELS_ACROSS; tap++)
    {
        int2 aside = int2(tap % PIXELS_ACROSS, tap / PIXELS_ACROSS) - PIXELS_OF_HALF_A_PATCH;
        int2 there = int2(pixel) + aside;

        if (any(there < 0) || any(there >= int2(frame.size)))
        {
            continue;
        }

        uint2 at = uint2(there);

        if (away[at] <= 0.0 || !lightSeepsAt(at) || !isOfOneThing(instance, instanceSeenAt(at)))
        {
            continue;
        }

        float apart = length(throughPixel(float2(at) + 0.5 - frame.jitter) * away[at] - surface.place);
        float2 within = select(abs(aside) == PIXELS_OF_HALF_A_PATCH, 0.5, 1.0);
        float3 weight = exp(-apart / alike) * (within.x * within.y) + (all(aside == 0) ? LEAST_ALIKE : 0.0);

        sum += risen[at].rgb * weight;
        together += weight;
    }

    return seeping.gives() * passedBeneath(surface, -normalize(surface.place)) * sum / together;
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

    float far = away[pixel];
    float3 found = lit[pixel].rgb;

    if (far > 0.0 && lightSeepsAt(pixel))
    {
        found += surfacedAt(pixel, far);
    }

    light[pixel] = float4(sound(found, MOST_LIGHT), 1.0);
}
