import generated.colour;

static const uint HALVED_ACROSS = 1;
static const uint HALVED_DOWN = 2;
static const uint CHROMA_TOGETHER = 4;
static const uint RAISED_BY_ITS_LUMINANCE = 8;

struct Projecting
{
    float4 toSignal[3];
    float4 toWorking[3];
    float gain;
    float power;
    uint2 size;
    float whole;
    uint below;
    uint laid;
};

[[vk::binding(0, 0)]] Texture2D<float> luma;
[[vk::binding(1, 0)]] Texture2D<float2> blue;
[[vk::binding(2, 0)]] Texture2D<float2> red;
[[vk::binding(3, 0)]] Texture2D<float> curve;
[[vk::binding(4, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> light;
[[vk::push_constant]] Projecting projecting;

bool isLaid(uint how)
{
    return (projecting.laid & how) != 0;
}

float codeOf(float stored)
{
    return float(uint(stored * projecting.whole + 0.5) >> projecting.below);
}

float2 chromaAt(int2 at, int2 last)
{
    int3 texel = int3(clamp(at, int2(0), last), 0);
    float2 found = blue.Load(texel);
    float other = isLaid(CHROMA_TOGETHER) ? found.y : red.Load(texel).x;

    return float2(codeOf(found.x), codeOf(other));
}

float2 chromaSpreadTo(uint2 at)
{
    bool2 halved = bool2(isLaid(HALVED_ACROSS), isLaid(HALVED_DOWN));
    int2 last = int2(select(halved, (projecting.size + 1) / 2, projecting.size)) - 1;
    float2 sited = float2(
        halved.x ? float(at.x) / 2.0 : float(at.x),
        halved.y ? max((float(at.y) + 0.5) / 2.0 - 0.5, 0.0) : float(at.y));
    int2 corner = int2(floor(sited));
    float2 share = sited - floor(sited);

    float2 upper = lerp(chromaAt(corner, last), chromaAt(corner + int2(1, 0), last), share.x);
    float2 lower = lerp(chromaAt(corner + int2(0, 1), last), chromaAt(corner + int2(1, 1), last), share.x);

    return lerp(upper, lower, share.y);
}

float curveAt(uint step)
{
    return curve.Load(int3(step % ACROSS_A_CURVE, step / ACROSS_A_CURVE, 0));
}

float throughTheCurve(float signal)
{
    float last = float(STEPS_OF_A_CURVE - 1);
    float at = clamp((signal - CURVE_READ_FROM) / (CURVE_READ_UP_TO - CURVE_READ_FROM) * last, 0.0, last);
    uint below = min(uint(at), STEPS_OF_A_CURVE - 2);

    return lerp(curveAt(below), curveAt(below + 1), at - float(below));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    if (any(thread.xy >= projecting.size))
    {
        return;
    }

    float4 codes = float4(codeOf(luma.Load(int3(thread.xy, 0))), chromaSpreadTo(thread.xy), 1.0);
    float3 found = float3(
        throughTheCurve(dot(projecting.toSignal[0], codes)),
        throughTheCurve(dot(projecting.toSignal[1], codes)),
        throughTheCurve(dot(projecting.toSignal[2], codes)));

    if (isLaid(RAISED_BY_ITS_LUMINANCE))
    {
        float3 weights = float3(projecting.toWorking[0].w, projecting.toWorking[1].w, projecting.toWorking[2].w);

        found *= projecting.gain * pow(max(dot(weights, found), 0.0), projecting.power);
    }

    light[thread.xy] = float4(
        dot(projecting.toWorking[0].xyz, found),
        dot(projecting.toWorking[1].xyz, found),
        dot(projecting.toWorking[2].xyz, found),
        1.0);
}
