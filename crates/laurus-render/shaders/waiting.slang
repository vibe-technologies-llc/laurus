import shared.covering;

static const float BACKDROP = 0.012;
static const float BRIGHT = 0.35;
static const float DOTS = 3.0;
static const float APART = 0.045;
static const float RADIUS = 0.009;
static const float SOFT = 0.0015;
static const float TURNS_A_SECOND = 0.55;
static const float LAG = 0.16;
static const float TAU = 6.2831853;

struct Waiting
{
    float seconds;
    float acrossOverDown;
};

[[vk::push_constant]] Waiting waiting;

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    return covering(index);
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    float2 at = (varying.at - 0.5) * float2(waiting.acrossOverDown, 1.0);
    float light = BACKDROP;

    for (float dot = 0.0; dot < DOTS; dot += 1.0)
    {
        float2 centre = float2((dot - (DOTS - 1.0) * 0.5) * APART, 0.0);
        float swell = 0.5 - 0.5 * cos((waiting.seconds * TURNS_A_SECOND - dot * LAG) * TAU);
        float inside = 1.0 - smoothstep(RADIUS - SOFT, RADIUS + SOFT, length(at - centre));

        light = lerp(light, lerp(BACKDROP * 3.0, BRIGHT, swell * swell), inside);
    }

    return float4(light, light, light, 1.0);
}
