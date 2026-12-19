module display;

import generated.colour;

public struct Display
{
    public float3x3 encodedFromWorking;
    public float signalOfReferenceWhite;
    public float signalOfPeak;
    public float headroom;
    public uint transfer;
};

float curved(float light, uint transfer)
{
    switch (transfer)
    {
    case TRANSFER_SRGB:
        return light <= SRGB_LINEAR_BELOW
            ? light * SRGB_SLOPE
            : (1.0 + SRGB_OFFSET) * pow(light, 1.0 / SRGB_EXPONENT) - SRGB_OFFSET;

    case TRANSFER_GAMMA_22:
        return pow(light, 1.0 / GAMMA_22);

    case TRANSFER_PQ:
        float powered = pow(light, PQ_M1);

        return pow((PQ_C1 + PQ_C2 * powered) / (1.0 + PQ_C3 * powered), PQ_M2);

    default:
        return light;
    }
}

public float3 encoded(float3 working, Display display)
{
    float3 signal = mul(display.encodedFromWorking, working) * display.signalOfReferenceWhite;
    float3 shown = clamp(signal, 0.0, display.signalOfPeak);

    return float3(
        curved(shown.r, display.transfer),
        curved(shown.g, display.transfer),
        curved(shown.b, display.transfer));
}
