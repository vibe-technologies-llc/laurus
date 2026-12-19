import generated.colour;
import shared.air;
import shared.viewed;
import shared.shape;

static const uint STEPS = 40;

[[vk::binding(1, 0)]] Texture2D<float4> passed;
[[vk::binding(2, 0)]] Texture2D<float4> gathered;
[[vk::binding(3, 0)]] SamplerState smooth;
[[vk::binding(4, 0)]] RWTexture2D<float4> sky;

float3 passedToward(float3 place, float3 sun)
{
    float height = length(place);

    return strikesTheGround(place, sun)
        ? float3(0.0)
        : passed.SampleLevel(smooth, passedAt(height, dot(place / height, sun)), 0.0).rgb;
}

float3 gatheredAt(float3 place, float3 sun)
{
    float height = length(place);
    float2 at = float2(dot(place / height, sun) * 0.5 + 0.5, (height - GROUND) / (TOP - GROUND));

    return gathered.SampleLevel(smooth, at, 0.0).rgb;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint width;
    uint height;

    sky.GetDimensions(width, height);

    if (thread.x >= width || thread.y >= height)
    {
        return;
    }

    float3 sun = frame.towardTheSun;
    float3 from = float3(0.0, GROUND + HEIGHT_OF_THE_EYE, 0.0);
    float3 along = skyFrom((float2(thread.xy) + 0.5) / float2(width, height), sun);
    bool grounded = strikesTheGround(from, along);
    float far = toSphere(from, along, grounded ? GROUND : TOP);
    float cosine = dot(along, sun);
    float3 through = 1.0;
    float3 light = 0.0;
    float before = 0.0;

    for (uint index = 0; index < STEPS; index++)
    {
        float share = float(index + 1) / float(STEPS);
        float reached = far * share * share;
        float step = reached - before;
        float3 place = from + along * (before + step * 0.5);
        Air air = airAt(length(place), frame.haze);
        float3 direct = passedToward(place, sun)
            * (air.rayleigh * rayleighPhase(cosine) + air.mie * miePhase(cosine));
        float3 scattered = direct + gatheredAt(place, sun) * (air.rayleigh + air.mie);
        float3 left = exp(-air.taken * step);

        light += through * scattered * (1.0 - left) / max(air.taken, 1e-7);
        through *= left;
        before = reached;
    }

    if (grounded)
    {
        float3 place = from + along * far;
        float3 up = normalize(place);
        float3 fallen = passedToward(place * 1.0001, sun) * max(dot(up, sun), 0.0) / PI
            + gatheredAt(place, sun);

        light += through * fallen * frame.groundReflectance;
    }

    sky[thread.xy] = float4(max(mul(WORKING_FROM_BT709, light) * frame.sunlight, 0.0), 1.0);
}
