import shared.air;
import shared.viewed;
import shared.shape;

static const uint DIRECTIONS = 64;
static const uint STEPS = 20;
static const float GOLDEN = 2.39996323;

[[vk::binding(1, 0)]] Texture2D<float4> passed;
[[vk::binding(2, 0)]] SamplerState smooth;
[[vk::binding(3, 0)]] RWTexture2D<float4> gathered;

float3 passedToward(float3 place, float3 sun)
{
    float height = length(place);

    return strikesTheGround(place, sun)
        ? float3(0.0)
        : passed.SampleLevel(smooth, passedAt(height, dot(place / height, sun)), 0.0).rgb;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint width;
    uint height;

    gathered.GetDimensions(width, height);

    if (thread.x >= width || thread.y >= height)
    {
        return;
    }

    float2 at = float2(thread.xy) / float2(width - 1, height - 1);
    float cosine = at.x * 2.0 - 1.0;
    float3 sun = float3(sqrt(max(1.0 - cosine * cosine, 0.0)), cosine, 0.0);
    float3 from = float3(0.0, GROUND + 0.01 + at.y * (TOP - GROUND - 0.02), 0.0);
    float3 once = 0.0;
    float3 again = 0.0;

    for (uint direction = 0; direction < DIRECTIONS; direction++)
    {
        float up = 1.0 - (float(direction) + 0.5) * 2.0 / float(DIRECTIONS);
        float out = sqrt(1.0 - up * up);
        float around = float(direction) * GOLDEN;
        float3 along = float3(out * cos(around), up, out * sin(around));
        bool grounded = strikesTheGround(from, along);
        float far = toSphere(from, along, grounded ? GROUND : TOP);
        float step = far / float(STEPS);
        float3 through = 1.0;

        for (uint index = 0; index < STEPS; index++)
        {
            float3 place = from + along * (step * (float(index) + 0.5));
            Air air = airAt(length(place), frame.haze);
            float3 scattering = air.rayleigh + air.mie;
            float3 left = exp(-air.taken * step);
            float3 kept = (1.0 - left) / max(air.taken, 1e-7);

            once += through * scattering * passedToward(place, sun) * kept / (4.0 * PI);
            again += through * scattering * kept;
            through *= left;
        }

        if (grounded)
        {
            float3 place = from + along * far;

            once += through * passedToward(place * 1.0001, sun)
                * (max(dot(normalize(place), sun), 0.0) * frame.groundReflectance / PI);
        }
    }

    once /= float(DIRECTIONS);
    again /= float(DIRECTIONS);
    gathered[thread.xy] = float4(once / (1.0 - min(again, 0.99)), 1.0);
}
