import shared.air;
import shared.dome;
import shared.shape;

static const uint STEPS = 40;

[[vk::binding(1, 0)]] Texture2D<float4> passedLow;
[[vk::binding(2, 0)]] Texture2D<float4> passedHigh;
[[vk::binding(3, 0)]] Texture2D<float4> gatheredLow;
[[vk::binding(4, 0)]] Texture2D<float4> gatheredHigh;
[[vk::binding(5, 0)]] SamplerState smooth;
[[vk::binding(6, 0)]] RWTexture2D<float4> sky;

Bands passedToward(float3 place, float3 sun)
{
    float height = length(place);

    return strikesTheGround(place, sun)
        ? Bands(0.0)
        : tabled(passedLow, passedHigh, smooth, passedAt(height, dot(place / height, sun)));
}

Bands around(float3 place, float3 sun)
{
    float height = length(place);

    return tabled(gatheredLow, gatheredHigh, smooth, gatheredAt(height, dot(place / height, sun)));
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

    float3 sun = dome.towardTheSun;
    float3 from = float3(0.0, dome.ground + dome.heightOfTheEye, 0.0);
    float3 along = skyFrom((float2(thread.xy) + 0.5) / float2(width, height), sun);
    bool grounded = strikesTheGround(from, along);
    float far = toSphere(from, along, grounded ? dome.ground : dome.top);
    float cosine = dot(along, sun);
    Bands through = 1.0;
    Bands light = 0.0;
    float before = 0.0;

    for (uint index = 0; index < STEPS; index++)
    {
        float share = float(index + 1) / float(STEPS);
        float reached = far * share * share;
        float step = reached - before;
        float3 place = from + along * (before + step * 0.5);
        Air air = airAt(length(place));
        Bands direct = passedToward(place, sun)
            * (air.rayleigh * rayleighPhase(cosine) + air.mie * miePhase(cosine));
        Bands scattered = direct + around(place, sun) * (air.rayleigh + air.mie);
        Bands left = passingThrough(air.taken, step);

        light += through * scattered * heldWithin(air.taken, left);
        through *= left;
        before = reached;
    }

    if (grounded)
    {
        float3 place = from + along * far;
        float3 up = normalize(place);
        Bands fallen = passedToward(place * 1.0001, sun) * (max(dot(up, sun), 0.0) / PI)
            + around(place, sun);

        light += through * fallen * dome.reflectance;
    }

    sky[thread.xy] = float4(max(seenAsLight(light), 0.0), 1.0);
}
