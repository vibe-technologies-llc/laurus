module dome;

import shared.shape;

public float2 skyAt(float3 toward, float3 sun)
{
    float around = atan2(toward.z, toward.x) - atan2(sun.z, sun.x);
    float up = asin(clamp(toward.y, -1.0, 1.0)) / (0.5 * PI);

    return float2(frac(around / (2.0 * PI)), 0.5 + 0.5 * signed(up) * sqrt(abs(up)));
}

public float3 skyFrom(float2 at, float3 sun)
{
    float around = at.x * 2.0 * PI + atan2(sun.z, sun.x);
    float bent = at.y * 2.0 - 1.0;
    float up = signed(bent) * bent * bent * 0.5 * PI;

    return float3(cos(up) * cos(around), sin(up), cos(up) * sin(around));
}
