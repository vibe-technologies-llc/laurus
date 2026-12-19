import generated.colour;
import shared.display;

static const float GREY_STEPS = 11.0;
static const float PERCEPTUAL_POWER = 2.2;
static const float BANDS = 3.0;
static const float SPACES = 3.0;
static const float PRIMARIES = 3.0;
static const float HALF_WIDTH_OF_THE_MARK = 0.002;
static const float HEIGHT_OF_THE_MARK = 0.2;

[[vk::push_constant]] Display display;

struct Varying
{
    float4 position : SV_Position;
    float2 at : TEXCOORD0;
};

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    Varying varying;
    float2 at = float2((index << 1) & 2, index & 2);

    varying.at = at;
    varying.position = float4(at * 2.0 - 1.0, 0.0, 1.0);

    return varying;
}

float3 greyScale(float across)
{
    float step = min(floor(across * GREY_STEPS), GREY_STEPS - 1.0);
    float grey = pow(step / (GREY_STEPS - 1.0), PERCEPTUAL_POWER);

    return float3(grey, grey, grey);
}

float3 rampPastReferenceWhite(float across, float down)
{
    float light = pow(across, PERCEPTUAL_POWER) * display.headroom;
    float referenceWhiteAt = pow(1.0 / display.headroom, 1.0 / PERCEPTUAL_POWER);
    bool marked = display.headroom > 1.0
        && down < HEIGHT_OF_THE_MARK
        && abs(across - referenceWhiteAt) < HALF_WIDTH_OF_THE_MARK;

    return marked ? float3(0.0, 0.0, 0.0) : float3(light, light, light);
}

float3 primaryAtTheGamutEdge(float across, float down)
{
    uint primary = uint(min(floor(across * PRIMARIES), PRIMARIES - 1.0));
    uint space = uint(min(floor(down * SPACES), SPACES - 1.0));
    float3 pure = float3(primary == 0 ? 1.0 : 0.0, primary == 1 ? 1.0 : 0.0, primary == 2 ? 1.0 : 0.0);

    switch (space)
    {
    case 0:
        return mul(WORKING_FROM_BT709, pure);

    case 1:
        return mul(WORKING_FROM_DISPLAY_P3, pure);

    default:
        return pure;
    }
}

float3 pattern(float2 at)
{
    float band = min(floor(at.y * BANDS), BANDS - 1.0);
    float down = at.y * BANDS - band;

    switch (uint(band))
    {
    case 0:
        return greyScale(at.x);

    case 1:
        return rampPastReferenceWhite(at.x, down);

    default:
        return primaryAtTheGamutEdge(at.x, down);
    }
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    return float4(encoded(pattern(saturate(varying.at)), display), 1.0);
}
