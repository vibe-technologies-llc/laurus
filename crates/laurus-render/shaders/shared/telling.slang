module telling;

import generated.colour;

static const float SIGNAL = 2.2;

public float3 asSignal(float3 signal)
{
    return mul(WORKING_FROM_BT709, pow(saturate(signal), SIGNAL));
}

public float3 ramped(float share)
{
    static const float3 PARTS[7] = {
        float3(0.277727, 0.005407, 0.334100),
        float3(0.105093, 1.404614, 1.384590),
        float3(-0.330862, 0.214848, 0.095095),
        float3(-4.634230, -5.799101, -19.332441),
        float3(6.228270, 14.179933, 56.690553),
        float3(4.776385, -13.745145, -65.353033),
        float3(-5.435456, 4.645853, 26.312435) };

    float held = saturate(share);
    float3 sum = PARTS[6];

    for (int part = 5; part >= 0; part--)
    {
        sum = sum * held + PARTS[part];
    }

    return asSignal(sum);
}

public uint mixed(uint value)
{
    value = (value ^ (value >> 16)) * 0x45d9f3bu;
    value = (value ^ (value >> 16)) * 0x45d9f3bu;

    return value ^ (value >> 16);
}

public float3 ofANumber(uint number)
{
    uint drawn = mixed(number + 1);

    return asSignal(0.2 + 0.75 * float3(uint3(drawn, drawn >> 8, drawn >> 16) & 255) / 255.0);
}
