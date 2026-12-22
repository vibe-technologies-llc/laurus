module leaning;

import shared.shape;

static const float MOST_FOCUSED = 0.98;
static const float LEAST_ANSWERED = 0.05;
static const float LEAST_COSINE = 0.15;

public float4 leaningOf(float3 toward, float bright, float cosine)
{
    return float4(toward, 1.0) * (bright / max(cosine, LEAST_COSINE));
}

float answeredFrom(float3 leaning, float focused, float3 normal)
{
    float faced = dot(leaning, normal) * 0.5 + 0.5;
    float power = 1.0 + 2.0 * focused;
    float even = (1.0 - focused) / (1.0 + focused);

    return 0.5 * (even + (1.0 - even) * (power + 1.0) * pow(saturate(faced), power));
}

public float answeredAgainstTheFlat(float4 leaning, float3 normal, float3 flat, float letsThrough)
{
    float along = length(leaning.xyz);

    if (leaning.w <= 0.0 || along <= 0.0)
    {
        return 1.0;
    }

    float focused = min(along / leaning.w, MOST_FOCUSED);
    float3 toward = leaning.xyz / along;
    float2 before = float2(answeredFrom(toward, focused, normal), answeredFrom(toward, focused, flat));
    float2 behind = float2(answeredFrom(toward, focused, -normal), answeredFrom(toward, focused, -flat));
    float2 answered = max(lerp(before, behind, letsThrough), LEAST_ANSWERED);

    return answered.x / answered.y;
}
