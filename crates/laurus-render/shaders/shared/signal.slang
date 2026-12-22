module signal;

import generated.colour;

public float3 onTheSignalCurve(float3 light)
{
    float3 far = abs(light);
    float3 powered = (1.0 + SRGB_OFFSET) * pow(far, 1.0 / SRGB_EXPONENT) - SRGB_OFFSET;

    return sign(light) * select(far <= SRGB_LINEAR_BELOW, far * SRGB_SLOPE, powered);
}

public float3 offTheSignalCurve(float3 signal)
{
    float3 far = abs(signal);
    float3 powered = pow((far + SRGB_OFFSET) / (1.0 + SRGB_OFFSET), SRGB_EXPONENT);

    return sign(signal)
        * select(far <= SRGB_LINEAR_BELOW * SRGB_SLOPE, far / SRGB_SLOPE, powered);
}
