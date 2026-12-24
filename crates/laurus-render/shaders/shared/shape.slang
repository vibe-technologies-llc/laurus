module shape;

public static const float PI = 3.14159265;

public float signed(float part)
{
    return part < 0.0 ? -1.0 : 1.0;
}

public float2 folded(float3 direction)
{
    float3 scaled = direction / (abs(direction.x) + abs(direction.y) + abs(direction.z));

    if (scaled.z >= 0.0)
    {
        return scaled.xy;
    }

    return (1.0 - abs(scaled.yx)) * float2(signed(scaled.x), signed(scaled.y));
}

public float3 unfolded(float2 packed)
{
    float3 direction = float3(packed, 1.0 - abs(packed.x) - abs(packed.y));
    float under = max(-direction.z, 0.0);

    direction.x -= signed(direction.x) * under;
    direction.y -= signed(direction.y) * under;

    return normalize(direction);
}

public void across(float3 normal, out float3 first, out float3 second)
{
    acrossFrom(signed(normal.z), normal, first, second);
}

public void acrossFrom(float side, float3 normal, out float3 first, out float3 second)
{
    float a = -1.0 / (side + normal.z);
    float b = normal.x * normal.y * a;

    first = float3(1.0 + side * normal.x * normal.x * a, side * b, -side * normal.x);
    second = float3(b, side + normal.y * normal.y * a, -normal.y);
}

public float3 turnedTo(float3 normal, float3 local)
{
    float3 first;
    float3 second;

    across(normal, first, second);

    return first * local.x + second * local.y + normal * local.z;
}

public float3 pushedOff(float3 place, float3 facing)
{
    static const float ORIGIN = 1.0 / 32.0;
    static const float FLOAT_SCALE = 1.0 / 65536.0;
    static const float INT_SCALE = 256.0;

    int3 steps = int3(INT_SCALE * facing);
    float3 stepped = float3(
        asfloat(asint(place.x) + (place.x < 0.0 ? -steps.x : steps.x)),
        asfloat(asint(place.y) + (place.y < 0.0 ? -steps.y : steps.y)),
        asfloat(asint(place.z) + (place.z < 0.0 ? -steps.z : steps.z)));

    return float3(
        abs(place.x) < ORIGIN ? place.x + FLOAT_SCALE * facing.x : stepped.x,
        abs(place.y) < ORIGIN ? place.y + FLOAT_SCALE * facing.y : stepped.y,
        abs(place.z) < ORIGIN ? place.z + FLOAT_SCALE * facing.z : stepped.z);
}
