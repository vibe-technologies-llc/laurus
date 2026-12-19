import shared.air;
import shared.shape;

static const uint DIRECTIONS = 64;
static const uint STEPS = 20;
static const float GOLDEN = 2.39996323;

[[vk::binding(1, 0)]] Texture2D<float4> passedLow;
[[vk::binding(2, 0)]] Texture2D<float4> passedHigh;
[[vk::binding(3, 0)]] SamplerState smooth;
[[vk::binding(4, 0)]] RWTexture2D<float4> gatheredLow;
[[vk::binding(5, 0)]] RWTexture2D<float4> gatheredHigh;

Bands passedToward(float3 place, float3 sun)
{
    float height = length(place);

    return strikesTheGround(place, sun)
        ? Bands(0.0)
        : tabled(passedLow, passedHigh, smooth, passedAt(height, dot(place / height, sun)));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint width;
    uint height;

    gatheredLow.GetDimensions(width, height);

    if (thread.x >= width || thread.y >= height)
    {
        return;
    }

    float2 held = gatheredFrom(float2(thread.xy) / float2(width - 1, height - 1));
    float cosine = held.y;
    float3 sun = float3(sqrt(max(1.0 - cosine * cosine, 0.0)), cosine, 0.0);
    float3 from = float3(0.0, held.x, 0.0);
    Bands once = 0.0;
    Bands again = 0.0;

    for (uint direction = 0; direction < DIRECTIONS; direction++)
    {
        float up = 1.0 - (float(direction) + 0.5) * 2.0 / float(DIRECTIONS);
        float out = sqrt(1.0 - up * up);
        float around = float(direction) * GOLDEN;
        float3 along = float3(out * cos(around), up, out * sin(around));
        bool grounded = strikesTheGround(from, along);
        float far = toSphere(from, along, grounded ? dome.ground : dome.top);
        float step = far / float(STEPS);
        Bands through = 1.0;

        for (uint index = 0; index < STEPS; index++)
        {
            float3 place = from + along * (step * (float(index) + 0.5));
            Air air = airAt(length(place));
            Bands scattering = air.rayleigh + air.mie;
            Bands left = passingThrough(air.taken, step);
            Bands kept = through * scattering * heldWithin(air.taken, left);

            once += kept * passedToward(place, sun) / (4.0 * PI);
            again += kept;
            through *= left;
        }

        if (grounded)
        {
            float3 place = from + along * far;

            once += through * passedToward(place * 1.0001, sun)
                * (max(dot(normalize(place), sun), 0.0) * dome.reflectance / PI);
        }
    }

    once /= float(DIRECTIONS);
    again /= float(DIRECTIONS);
    gatheredLow[thread.xy] = once[0] / (1.0 - min(again[0], 0.99));
    gatheredHigh[thread.xy] = once[1] / (1.0 - min(again[1], 0.99));
}
